//! What a step can prove to another service about itself (CI-21), and that such a service can check it
//! with nothing but what this server publishes.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use objects::Oid;
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use serde_json::{Value, json};
use server::proofs::Keys;
use sim::world::{self, Pushing};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tower::ServiceExt;
use workflows::vault::Vault;

const AWS: &str = "sts.amazonaws.com";
const ME: &str = "https://plumbline.example";

struct Org {
    engine: Arc<Engine>,
    files: Files,
    boss: Actor,
    repo: String,
    machine: String,
    now: AtomicU64,
}
impl Org {
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        // The key for secrets was changed once.
        let keys = [[2; 32], [1; 32]];
        let engine = engine.with(Vault::new(keys.to_vec()).unwrap()).with(Keys::new(&keys, ME).service());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        let now = AtomicU64::new(1_800_000_000_000);
        let mut o = Org { engine: Arc::new(engine), files, boss, repo: String::new(), machine: String::new(), now };
        o.repo = id(&o.ok("code.create", json!({ "name": "shop", "visibility": "private" })));
        o.machine = id(&o.ok("machines.add", json!({ "place": "org", "name": "M", "hash": sha256_hex(b"key") })));
        o
    }
    fn now(&self) -> u64 {
        self.now.load(Ordering::Relaxed)
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        world::ask(&self.engine, "r", who, op, input, None, self.now()).map(|r| r.output)
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.ask(&self.boss, op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn place(&self) -> String {
        format!("repo:{}", self.repo)
    }
    fn on(&self, text: &str) -> String {
        id(&self.ok("workflows.save", json!({ "place": self.place(), "text": text, "on": true })))
    }
    fn push(&self, branch: &str, from: Option<Oid>, parents: &[Oid], files: &[(&str, &str)]) -> Oid {
        let p = Pushing { repo: &self.repo, branch, from, parents, files };
        world::push(&self.engine, &self.files, "r", &self.boss, &p, self.now()).unwrap()
    }
    fn machine(&self, op: &str, mut input: Value) -> Result<Value, Fault> {
        input["machine"] = self.machine.clone().into();
        input["key"] = "key".into();
        self.ask(&Actor::nobody("api"), op, input)
    }
    /// What the machine is given to do next, once nothing more happens by itself.
    fn take(&self) -> Value {
        let e = &self.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, self.now()).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", self.now()).unwrap())
        {}
        self.machine("machines.take", json!({})).unwrap()["work"].clone()
    }
    fn finish(&self, w: &Value) {
        self.machine("machines.finish", json!({ "attempt": w["attempt"], "ok": true })).unwrap();
    }
    fn proof(&self, w: &Value) -> Result<String, Fault> {
        let got = self.machine("machines.secrets", json!({ "attempt": w["attempt"] }))?;
        Ok(got["proofs"]["TOKEN_FILE"].as_str().unwrap_or_else(|| panic!("{got}")).to_owned())
    }
    /// What the proofs of all steps that wait say, by the workflow and what it is for.
    fn all(&self) -> Vec<Value> {
        let mut all = Vec::new();
        loop {
            let w = self.take();
            if w.is_null() {
                return all;
            }
            if !w["prove"].is_null() {
                all.push(says(&self.proof(&w).unwrap()));
            }
            self.finish(&w);
        }
    }
    async fn get(&self, at: &str) -> (StatusCode, Value) {
        let router = server::http::router(self.engine.clone(), None);
        let r = router.oneshot(Request::get(at).body(Body::empty()).unwrap()).await.unwrap();
        let status = r.status();
        let body = axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap_or_default())
    }
    /// As another service does it: it knows the address of the issuer that somebody entered there, and
    /// finds the rest.
    async fn checked(&self, token: &str, issuer: &str) -> Value {
        let path = |url: &str| url.strip_prefix(ME).unwrap().to_owned();
        let (status, about) = self.get(&format!("{}/.well-known/openid-configuration", path(issuer))).await;
        assert_eq!((status, &about["issuer"]), (StatusCode::OK, &json!(issuer)));
        let keys = self.get(&path(about["jwks_uri"].as_str().unwrap())).await.1;
        let (signed, signature) = token.rsplit_once('.').unwrap();
        let header: Value = part(signed.split('.').next().unwrap());
        assert_eq!(header["alg"], "RS256");
        let key = keys["keys"].as_array().unwrap().iter().find(|k| k["kid"] == header["kid"]).unwrap();
        assert!(key.get("d").is_none() && keys["keys"].as_array().unwrap().len() == 2);
        let bytes = |v: &Value| URL_SAFE_NO_PAD.decode(v.as_str().unwrap()).unwrap();
        let key = RsaPublicKeyComponents { n: bytes(&key["n"]), e: bytes(&key["e"]) };
        let signature = URL_SAFE_NO_PAD.decode(signature).unwrap();
        key.verify(&RSA_PKCS1_2048_8192_SHA256, signed.as_bytes(), &signature).unwrap();
        // And not for anything else.
        assert!(key.verify(&RSA_PKCS1_2048_8192_SHA256, format!("{signed}x").as_bytes(), &signature).is_err());
        let says = says(token);
        let names: BTreeSet<&str> = says.as_object().unwrap().keys().map(String::as_str).collect();
        let told: BTreeSet<&str> =
            about["claims_supported"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(names.is_subset(&told), "{names:?}");
        says
    }
}
fn id(of: &Value) -> String {
    of["id"].as_str().unwrap_or_else(|| panic!("{of}")).to_owned()
}
fn part(text: &str) -> Value {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(text).unwrap()).unwrap()
}
fn says(token: &str) -> Value {
    part(token.split('.').nth(1).unwrap())
}
fn with(on: &str, more: &str) -> String {
    format!(
        "name = 'Ship'\non = [{on}]\nmay = {{ prove = ['{AWS}']{more} }}\n\
         [[steps]]\nid = 'a'\nrun = 'aws s3 sync'\nprove = {{ TOKEN_FILE = '{AWS}' }}\n"
    )
}

#[tokio::test]
async fn another_service_can_check_who_a_step_is() {
    let o = Org::new();
    let w = o.on(&with("{ event = 'branch.moved' }, { by_hand = true }", ""));
    let main = o.push("main", None, &[], &[("a", "1")]);
    let work = o.take();
    assert_eq!(work["prove"], json!({ "TOKEN_FILE": AWS }));
    let token = o.proof(&work).unwrap();
    let said = says(&token);
    let issuer = said["iss"].as_str().unwrap();
    assert_eq!(o.checked(&token, issuer).await, said);
    let (organization, branch) = (said["organization_id"].as_str().unwrap(), said["branch_id"].as_str().unwrap());
    assert!(organization.len() > 8 && branch.len() > 8);
    assert_eq!(issuer, format!("{ME}/proofs/{organization}"));
    assert_eq!(said["sub"], format!("repo:{}:workflow:{w}:branch:{branch}", o.repo));
    assert_eq!(
        [&said["aud"], &said["repository"], &said["workflow"], &said["branch"], &said["commit"], &said["for"]],
        [&json!(AWS), &json!("shop"), &json!("Ship"), &json!("main"), &json!(main.to_string()), &json!("branch")]
    );
    // For minutes, and a new one each time.
    let now = o.now() / 1000;
    assert_eq!([&said["nbf"], &said["iat"], &said["exp"]], [&json!(now - 60), &json!(now), &json!(now + 600)]);
    for _ in 0..24 {
        o.now.fetch_add(10_000, Ordering::Relaxed);
        o.machine("machines.renew", json!({ "attempt": work["attempt"] })).unwrap();
    }
    let next = says(&o.proof(&work).unwrap());
    assert!(next["jti"] != said["jti"] && next["exp"] == now + 840 && next["sub"] == said["sub"]);

    // It is a secret: what the step gives back is kept without it, and the log names only the service.
    let output = json!({ "it": format!("<{token}>") });
    o.machine("machines.finish", json!({ "attempt": work["attempt"], "ok": true, "output": output })).unwrap();
    let run = o.ok("runs.get", json!({ "run": work["attempt"]["run"] }));
    assert_eq!(run["steps"][0]["output"]["it"], "<***>");
    assert!(o.proof(&work).is_err(), "the step has ended");
    let log = o.engine.look("r", o.boss.clone(), o.now(), |v| v.log(0, 1000)).unwrap().0;
    let given: Vec<_> = log.iter().flat_map(|r| &r.events).filter(|e| e.kind == "proof.given").collect();
    assert_eq!((given.len(), &given[0].data["service"]), (1, &json!(AWS)));

    // Nothing says which organizations there are, and nothing that is no id is answered.
    assert_eq!(o.get("/proofs/another/keys").await.0, StatusCode::OK);
    assert_eq!(o.get("/proofs/a%22b/keys").await.0, StatusCode::NOT_FOUND);
}

/// CI-21: what is only meant for a branch never says that it is of the branch.
#[test]
fn a_proof_says_what_its_run_is_for() {
    let o = Org::new();
    o.on(&with(
        "{ event = 'branch.moved' }, { event = 'queue.testing' }, { event = 'pull.created' }, { by_hand = true }",
        "",
    ));
    let ends = |all: &[Value]| -> Vec<String> {
        all.iter().map(|s| s["sub"].as_str().unwrap().split(':').nth(4).unwrap().to_owned()).collect()
    };
    let main = o.push("main", None, &[], &[("a", "1")]);
    let first = o.all();
    assert_eq!(ends(&first), ["branch"]);
    let next = o.push("next", None, &[main], &[("a", "1"), ("b", "2")]);
    let of_next = o.all();
    assert_eq!((&of_next[0]["branch"], of_next.len()), (&json!("next"), 1));
    assert_ne!(of_next[0]["sub"], first[0]["sub"]);

    o.on("name = 'T'\non = [{ event = 'branch.moved' }, { event = 'queue.testing' }]\n\
          [[steps]]\nid = 'a'\nrun = 'test'\ncheck = 'tests'\n");
    let rule = json!({ "pattern": "main", "queue": true, "checks": ["tests"] });
    o.ok("code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "One at a time." }));
    let pull = json!({ "repo": o.repo, "branch": "next", "title": "Next", "description": "D" });
    let pull = o.ok("pulls.create", pull)["pull"]["id"].clone();
    let opened = o.all();
    assert_eq!(ends(&opened), ["pull_request"]);
    // Repeating it by hand changes nothing about what it is for.
    o.ok("runs.rerun", json!({ "run": opened[0]["run"] }));
    let repeated = o.all();
    assert_eq!((ends(&repeated), &repeated[0]["sub"]), (vec!["pull_request".into()], &opened[0]["sub"]));
    o.ok("queue.add", json!({ "pull": pull, "head": next }));
    let all = o.all();
    let queued: Vec<&Value> = all.iter().filter(|s| s["for"] == "merge_queue").collect();
    assert_eq!(queued.len(), 1, "{all:?}");
    assert!(queued[0].get("branch").is_none());
    // It landed, which is a push to main like any other.
    assert!(all.iter().any(|s| s["sub"] == first[0]["sub"]), "{all:?}");
}

/// CI-21: identifiers are never used again, so whoever takes a name does not get what it could do.
#[test]
fn a_branch_with_the_name_of_an_old_one_is_another_branch() {
    let o = Org::new();
    let w = o.on(&with("{ event = 'branch.moved' }", ""));
    let main = o.push("main", None, &[], &[("a", "1")]);
    o.all();
    let old = o.push("release", None, &[main], &[("a", "2")]);
    let first = o.all().pop().unwrap();
    let more = o.push("release", Some(old), &[old], &[("a", "3")]);
    let same = o.all().pop().unwrap();
    assert_eq!((&same["branch"], &same["sub"]), (&json!("release"), &first["sub"]));
    let gone = json!([{ "name": "refs/heads/release", "from": more }]);
    o.ok("code.push", json!({ "repo": o.repo, "moves": gone }));
    o.all();
    let asked = |branch: &str| {
        let r = o.ok("workflows.proofs", json!({ "workflow": w, "branch": branch }));
        let case = r["cases"].as_array().unwrap().iter().find(|c| c["for"] == "branch").unwrap().clone();
        assert_eq!((&r["issuer"], &r["services"]), (&first["iss"], &json!([AWS])));
        case["subject"].clone()
    };
    assert_eq!(asked("release"), Value::Null);
    o.push("release", None, &[main], &[("a", "4")]);
    let other = o.all().pop().unwrap();
    // What people are told to enter at the other service is what comes.
    assert_eq!(asked("release"), other["sub"]);
    assert_eq!(other["branch"], "release");
    assert_ne!(other["sub"], first["sub"]);
}

/// CI-21: a guest who can read the workflow sees the same, though the organization's own record is
/// not for guests.
#[test]
fn a_guest_is_told_the_same_issuer() {
    let o = Org::new();
    let w = o.on(&with("{ by_hand = true }", ""));
    let guest = id(&o.ok("access.add_member", json!({ "name": "Guest", "kind": "person", "role": "guest" })));
    let to = json!({ "place": o.place(), "to": { "member": guest }, "level": "read" });
    o.ok("access.give", to);
    let asked = json!({ "workflow": w });
    let told = o.ask(&Actor::member(&guest, "web"), "workflows.proofs", asked.clone()).unwrap();
    assert!(told["issuer"].is_string());
    assert_eq!(told, o.ok("workflows.proofs", asked));
}

/// CI-21, CI-9: only a deployment that the target's policy allowed names the target.
#[test]
fn only_a_deployment_proves_that_it_is_for_a_target() {
    let o = Org::new();
    o.ok("targets.set", json!({ "place": o.place(), "name": "production", "policy": { "branches": ["main"] } }));
    let more = ", deploy = ['production']";
    let text = with("{ event = 'branch.moved' }", more);
    let w = o.on(&(text
        + "deploy = { to = 'production' }\n[[steps]]\nid = 'after'\nrun = 'true'\n\
                   prove = { TOKEN_FILE = 'sts.amazonaws.com' }\n"));
    let main = o.push("main", None, &[], &[("a", "1")]);
    let all = o.all();
    let of = |s: &Value| (s["step"].as_str().unwrap().to_owned(), s["for"].as_str().unwrap().to_owned());
    let found: Vec<_> = all.iter().map(of).collect();
    assert_eq!(found, [("a".into(), "target".into()), ("after".into(), "branch".into())]);
    assert_eq!(all[0]["target"], "production");
    assert!(all[0]["sub"].as_str().unwrap().ends_with(&format!(":target:{}", all[0]["target_id"].as_str().unwrap())));
    let asked = o.ok("workflows.proofs", json!({ "workflow": w }));
    let subjects: Vec<&Value> = asked["cases"].as_array().unwrap().iter().map(|c| &c["subject"]).collect();
    assert_eq!(subjects[..2], [&all[0]["sub"], &all[1]["sub"]]);
    // The policy does not allow it from there, so there is no deployment and no proof of one.
    o.push("next", None, &[main], &[("a", "2")]);
    assert!(o.all().iter().all(|s| s["for"] != "target"));
}

/// G14, ACC-14, CODE-18: a proof lets a step in somewhere, as a secret does.
#[test]
fn a_proof_is_given_like_a_secret() {
    let o = Org::new();
    let text = with("{ by_hand = true }", ", reach = ['site.example']");
    let w = o.on(&(text + "[[steps]]\nid = 'b'\nrun = 'x'\nprove = { TOKEN_FILE = 'sts.amazonaws.com' }\n"));
    let run = o.ok("workflows.start", json!({ "workflow": w }));
    let first = o.take();
    let said = says(&o.proof(&first).unwrap());
    assert_eq!(said["for"], "by_hand");
    // It loads something from an address outside, which can decide what later steps do.
    let told = json!({ "attempt": first["attempt"], "reaches": "site.example" });
    o.machine("machines.renew", told).unwrap();
    // It has the one from before in any case, and using a proof is a connection too.
    let ask = |renew: bool| o.machine("machines.secrets", json!({ "attempt": first["attempt"], "renew": renew }));
    assert_eq!(says(ask(true).unwrap()["proofs"]["TOKEN_FILE"].as_str().unwrap())["for"], "by_hand");
    o.finish(&first);
    assert_eq!(o.take(), Value::Null);
    let run = o.ok("runs.get", json!({ "run": run["id"] }));
    let note = run["steps"][1]["note"].as_str().unwrap();
    assert!(run["steps"][1]["state"] == "failed" && note.contains("no proof of who it is"), "{note}");

    // A program with a person's key cannot give a workflow a way into another service.
    let program = Actor { in_person: false, ..o.boss.clone() };
    let save = json!({ "place": o.place(), "text": with("{ by_hand = true }", ""), "on": true });
    let refused = format!("{:?}", o.ask(&program, "workflows.save", save).unwrap_err());
    assert!(refused.contains("can let the workflow in without a key"), "{refused}");
    // The workflow has to say that it does this.
    let hidden = with("{ by_hand = true }", "").replace(&format!("prove = ['{AWS}']"), "");
    let refused = o.ask(&o.boss, "workflows.save", json!({ "place": o.place(), "text": hidden })).unwrap_err();
    assert!(format!("{refused:?}").contains("Add sts.amazonaws.com to may.prove"), "{refused:?}");
}
