//! Workflows over HTTP: requests from other services, and what a machine is given.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use axum::body::Body;
use axum::http::{Request, StatusCode};
use files::store::Files;
use hmac::{Hmac, Mac};
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use sim::world;
use std::sync::Arc;
use tower::ServiceExt;
use workflows::vault::Vault;

const HOOK: &str = "a secret shared with them";
const TOKEN: &str = "npm_0123456789";

struct Site {
    engine: Arc<Engine>,
    boss: Actor,
}
impl Site {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let engine = Arc::new(engine.with(Vault::new(vec![[1; 32]]).unwrap()));
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "api") };
        let s = Site { engine, boss };
        s.must("secrets.set", json!({ "place": "team:core", "name": "HOOK", "value": HOOK }));
        s.must("secrets.set", json!({ "place": "org", "name": "TOKEN", "value": TOKEN }));
        s.must("machines.add", json!({ "place": "org", "name": "M", "hash": sha256_hex(b"key") }));
        s
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        world::ask(&self.engine, "r", who, op, input, None, 5).map(|r| r.output)
    }
    fn must(&self, op: &str, input: Value) -> Value {
        self.ask(&self.boss, op, input).unwrap()
    }
    fn workflow(&self, text: &str) -> String {
        let w = self.must("workflows.save", json!({ "place": "team:core", "text": text }))["id"].clone();
        self.must("workflows.turn_on", json!({ "workflow": w }));
        w.as_str().unwrap().to_owned()
    }
    fn machine(&self, op: &str, mut input: Value) -> Result<Value, Fault> {
        input["machine"] = self.must("machines.list", json!({ "place": "org" }))["items"][0]["machine"]["id"].clone();
        input["key"] = "key".into();
        self.ask(&Actor::nobody("api"), op, input)
    }
    fn tick(&self) {
        while self.engine.ring("r", "workflows.queue", 5).unwrap() {}
    }
    fn runs(&self) -> Vec<Value> {
        self.must("runs.list", json!({ "place": "team:core" }))["items"].as_array().unwrap().clone()
    }
    async fn hook(&self, at: &str, id: &str, body: &str, key: &str) -> StatusCode {
        let mut m = Hmac::<sha2::Sha256>::new_from_slice(key.as_bytes()).unwrap();
        m.update(body.as_bytes());
        let hex: String = m.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect();
        let r = Request::post(format!("/hooks/r/{at}"))
            .header("x-hub-signature-256", format!("sha256={hex}"))
            .header("x-github-delivery", id);
        let r = r.body(Body::from(body.to_owned())).unwrap();
        server::http::router(self.engine.clone(), None).oneshot(r).await.unwrap().status()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_signed_request_starts_one_run_and_any_other_none() {
    let s = Site::new();
    let id = s.workflow(
        "name = 'W'\non = [{ request = 'deploy', signed_with = 'HOOK', when = \"event.data.body.env == 'prod'\" }]\n\
         may = { secrets = ['HOOK', 'TOKEN'] }\n[[steps]]\nid = 'a'\nrun = 'true'\nsecrets = ['TOKEN']\n",
    );
    let (at, body) = (format!("{id}/deploy"), r#"{"env":"prod"}"#);
    assert_eq!(s.hook(&at, "1", body, "a guess").await, StatusCode::UNAUTHORIZED);
    // What does not exist answers the same.
    assert_eq!(s.hook(&format!("{id}/other"), "1", body, HOOK).await, StatusCode::UNAUTHORIZED);
    assert_eq!(s.hook("none/deploy", "1", body, HOOK).await, StatusCode::UNAUTHORIZED);
    assert!(s.runs().is_empty());
    // Sent twice, as services do when they do not hear back.
    assert_eq!(s.hook(&at, "1", body, HOOK).await, StatusCode::ACCEPTED);
    assert_eq!(s.hook(&at, "1", body, HOOK).await, StatusCode::ACCEPTED);
    assert_eq!(s.runs().len(), 1);
    // The condition reads the body. Its sender is not told that nothing started, its owner is.
    assert_eq!(s.hook(&at, "2", r#"{"env":"test"}"#, HOOK).await, StatusCode::ACCEPTED);
    assert_eq!(s.runs().len(), 1);
    let history = s.must("workflows.history", json!({ "workflow": id }));
    assert_eq!(history["items"][0]["outcome"]["not"]["reason"], "condition", "{history}");

    // What came in is from outside, so the run is given no secret, and says why.
    s.tick();
    assert_eq!(s.machine("machines.take", json!({})).unwrap()["work"], Value::Null);
    let run = s.must("runs.get", json!({ "run": s.runs()[0]["id"] }));
    let note = run["steps"][0]["note"].as_str().unwrap();
    assert_eq!(run["steps"][0]["state"], "failed");
    assert!(note.contains("not given TOKEN"), "{note}");
}

#[test]
fn a_secret_goes_to_the_step_that_names_it_while_it_runs_and_nowhere_else() {
    let s = Site::new();
    let id = s.workflow(
        "name = 'W'\non = [{ by_hand = true }]\nmay = { secrets = ['TOKEN'] }\n\
         [[steps]]\nid = 'with'\nrun = 'publish'\nsecrets = ['TOKEN']\n[[steps]]\nid = 'without'\nrun = 'true'\n",
    );
    s.must("workflows.start", json!({ "workflow": id }));
    s.tick();
    let work = s.machine("machines.take", json!({})).unwrap()["work"].clone();
    assert_eq!(work["secrets"], json!(["TOKEN"]));
    assert!(!work.to_string().contains(TOKEN));
    let attempt = json!({ "attempt": work["attempt"] });
    assert_eq!(s.machine("machines.secrets", attempt.clone()).unwrap()["values"], json!({ "TOKEN": TOKEN }));
    // It comes back in base64, inside something else.
    let output = json!({ "said": "eyJfYXV0aCI6Im5wbV8wMTIzNDU2Nzg5In0=", "plain": format!("<{TOKEN}>") });
    s.machine("machines.finish", json!({ "attempt": work["attempt"], "ok": true, "output": output, "note": TOKEN }))
        .unwrap();
    let run = s.must("runs.get", json!({ "run": work["attempt"]["run"] }));
    assert_eq!(run["steps"][0]["output"]["plain"], "<***>");
    assert!(run["steps"][0]["output"]["said"].as_str().unwrap().contains("***"), "{run}");
    assert!(!run.to_string().contains(TOKEN));
    // The step has ended, and the next one names no secret.
    assert!(s.machine("machines.secrets", attempt).is_err());
    let next = s.machine("machines.take", json!({})).unwrap()["work"].clone();
    assert_eq!(s.machine("machines.secrets", json!({ "attempt": next["attempt"] })).unwrap()["values"], json!({}));

    let listed = s.must("secrets.list", json!({ "place": "org" }));
    assert_eq!(listed["items"][0]["used_at"], 5);
    assert!(!listed.to_string().contains(TOKEN));
    let used = s.engine.look("r", s.boss.clone(), 5, |v| v.log(0, 1000)).unwrap().0;
    assert_eq!(used.iter().flat_map(|r| &r.events).filter(|e| e.kind == "secret.used").count(), 1);
}

/// Whatever a command loads can decide what later steps do, so the machine says where it goes first.
#[test]
fn a_step_after_one_that_reached_outside_is_given_no_secret() {
    let s = Site::new();
    let id = s.workflow(
        "name = 'W'\non = [{ by_hand = true }]\nmay = { secrets = ['TOKEN'], reach = ['pypi.org', 'site.example'] }\n\
         [[steps]]\nid = 'load'\nrun = 'load'\nsecrets = ['TOKEN']\n\
         [[steps]]\nid = 'publish'\nrun = 'publish'\nsecrets = ['TOKEN']\n",
    );
    let take = || {
        s.tick();
        s.machine("machines.take", json!({})).unwrap()["work"]["attempt"].clone()
    };
    let secret = |a: &Value| s.machine("machines.secrets", json!({ "attempt": a }));
    let reaches = |a: &Value, host: &str| {
        let told = s.machine("machines.renew", json!({ "attempt": a, "reaches": host })).unwrap();
        assert_eq!(told["go_on"], true);
    };
    let end = |a: &Value| s.machine("machines.finish", json!({ "attempt": a, "ok": true })).unwrap();
    let run = |of: &Value| s.must("runs.get", json!({ "run": of }));
    // Packages are part of the repository, which says which ones it uses.
    let first = s.must("workflows.start", json!({ "workflow": id }))["id"].clone();
    let load = take();
    reaches(&load, "pypi.org");
    end(&load);
    let publish = take();
    assert_eq!(secret(&publish).unwrap()["values"]["TOKEN"], TOKEN);
    end(&publish);
    assert_eq!(
        (&run(&first)["run"]["state"], &run(&first)["steps"][0]["reached"]),
        (&json!("succeeded"), &Value::Null)
    );

    let second = s.must("workflows.start", json!({ "workflow": id }))["id"].clone();
    let load = take();
    assert_eq!(secret(&load).unwrap()["values"]["TOKEN"], TOKEN);
    reaches(&load, "site.example");
    // From this moment on, and not only once the step has ended.
    assert!(secret(&load).is_err());
    end(&load);
    assert_eq!(take(), Value::Null);
    let failed = run(&second);
    assert_eq!(failed["steps"][0]["reached"], json!(["site.example"]));
    let note = failed["steps"][1]["note"].as_str().unwrap();
    assert!(note.contains("not given TOKEN") && note.contains("load was connected to site.example"), "{note}");

    // Keeping what it loaded keeps that. Doing all of it again begins as the first time.
    let again = s.must("runs.rerun", json!({ "run": second, "from_failed": true }))["id"].clone();
    assert_eq!(take(), Value::Null);
    assert_eq!(run(&again)["run"]["state"], "failed");
    s.must("runs.rerun", json!({ "run": second }));
    assert_eq!(secret(&take()).unwrap()["values"]["TOKEN"], TOKEN);
}

#[test]
fn a_step_acts_as_its_run_until_it_ends_and_not_longer() {
    let s = Site::new();
    let id = s.workflow(
        "name = 'W'\non = [{ by_hand = true }]\nmay = { write = ['team:core'] }\n[[steps]]\nid = 'a'\nrun = 'true'\n",
    );
    let run = s.must("workflows.start", json!({ "workflow": id }))["id"].clone();
    s.tick();
    let work = s.machine("machines.take", json!({ "token_hash": sha256_hex(b"token") })).unwrap()["work"].clone();
    let me = s.engine.sign_in("r", "token", "api", 6).unwrap();
    assert_eq!(me.run.as_deref(), run.as_str());
    let ticket = s.ask(&me, "tickets.create", json!({ "team": "core", "title": "From the step" }));
    assert!(ticket.is_ok(), "{ticket:?}");
    // It can do no more than the workflow, though its owner owns everything.
    assert!(s.ask(&me, "access.create_team", json!({ "name": "X", "handle": "x" })).is_err());
    let hash = sha256_hex(b"another");
    assert!(s.ask(&me, "access.add_token", json!({ "name": "Longer", "hash": hash })).is_err());
    // No other machine can take the token over.
    assert!(s.machine("machines.take", json!({ "token_hash": sha256_hex(b"token") })).is_err());
    s.machine("machines.finish", json!({ "attempt": work["attempt"], "ok": true })).unwrap();
    assert!(s.engine.sign_in("r", "token", "api", 7).is_err());
}

#[test]
fn a_secret_for_some_branches_or_places_is_given_to_no_other() {
    let s = Site::new();
    let id = s.workflow(
        "name = 'W'\non = [{ by_hand = true }]\nmay = { secrets = ['TOKEN'] }\n\
         [[steps]]\nid = 'a'\nrun = 'publish'\nsecrets = ['TOKEN']\n",
    );
    let limited = |more: Value| {
        let mut input = json!({ "place": "org", "name": "TOKEN" });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        s.must("secrets.set", input);
        let run = s.must("workflows.start", json!({ "workflow": id }))["id"].clone();
        s.tick();
        let taken = s.machine("machines.take", json!({})).unwrap()["work"].clone();
        let note = s.must("runs.get", json!({ "run": run }))["steps"][0]["note"].as_str().unwrap().to_owned();
        if !taken.is_null() {
            s.machine("machines.finish", json!({ "attempt": taken["attempt"], "ok": true })).unwrap();
        }
        (!taken.is_null(), note)
    };
    assert!(limited(json!({ "only_for": ["team:core"] })).0);
    assert!(!limited(json!({ "only_for": ["repo:x"] })).0);
    // Started by hand, nothing shows which branch it is for.
    let (given, note) = limited(json!({ "branches": ["main"] }));
    assert!(!given && note.contains("main"), "{note}");
    assert!(limited(json!({})).0);
}

/// ACC-14, CI-4: what an untrusted run leaves behind is a way in, if a trusted one starts from it.
#[tokio::test(flavor = "multi_thread")]
async fn a_trusted_run_never_starts_from_what_an_untrusted_one_saved() {
    let s = Site::new();
    let id = s.workflow(
        "name = 'W'\non = [{ by_hand = true }, { request = 'go', signed_with = 'HOOK' }]\nmay = { secrets = ['HOOK'] }\n\
         [[steps]]\nid = 'a'\nrun = 'true'\ncache = [{ name = 'deps', paths = ['deps'] }]\n",
    );
    let machine = s.must("machines.list", json!({ "place": "org" }))["items"][0]["machine"]["id"].clone();
    let take = || {
        s.tick();
        s.machine("machines.take", json!({})).unwrap()["work"]["attempt"].clone()
    };
    let find = |a: &Value| {
        s.machine("machines.cache", json!({ "attempt": a, "name": "deps", "wanted": sha256_hex(b"k") })).unwrap()["file"].clone()
    };
    let end = |a: &Value| s.machine("machines.finish", json!({ "attempt": a, "ok": true })).unwrap();
    let save = async |a: &Value| {
        let at =
            format!("run={}&at=0&item=0&attempt=1&cache=deps&key={}", a["run"].as_str().unwrap(), sha256_hex(b"k"));
        let r = Request::post(format!("/machines/r/files?{at}"))
            .header("authorization", format!("Machine {}:key", machine.as_str().unwrap()))
            .body(Body::from("planted"));
        let r = server::http::router(s.engine.clone(), None).oneshot(r.unwrap()).await.unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    };

    assert_eq!(s.hook(&format!("{id}/go"), "1", "{}", HOOK).await, StatusCode::ACCEPTED);
    let outside = take();
    save(&outside).await;
    let planted = find(&outside);
    assert!(planted.is_string());
    end(&outside);

    s.must("workflows.start", json!({ "workflow": id }));
    let own = take();
    assert_eq!(find(&own), Value::Null);
    // Nor by naming the file.
    let r = Request::get(format!(
        "/machines/r/files/{}?run={}&at=0&item=0&attempt=1",
        planted.as_str().unwrap(),
        own["run"].as_str().unwrap()
    ))
    .header("authorization", format!("Machine {}:key", machine.as_str().unwrap()))
    .body(Body::empty());
    let r = server::http::router(s.engine.clone(), None).oneshot(r.unwrap()).await.unwrap();
    assert_eq!(r.status(), StatusCode::NOT_FOUND);
    // The other way round is safe.
    save(&own).await;
    let good = find(&own);
    end(&own);
    assert!(good.is_string() && good != planted);
}

/// CI-10: a file stays as long as its step says, and then it is gone.
#[tokio::test(flavor = "multi_thread")]
async fn a_kept_file_is_there_until_its_day() {
    const DAY: u64 = 86_400_000;
    let s = Site::new();
    let id = s.workflow(
        "name = 'W'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'true'\n\
         keep = [{ path = 'report.html', days = 2 }, { path = 'log.txt' }]\n",
    );
    let run = s.must("workflows.start", json!({ "workflow": id }))["id"].as_str().unwrap().to_owned();
    s.tick();
    let work = s.machine("machines.take", json!({})).unwrap()["work"]["attempt"].clone();
    let machine = s.must("machines.list", json!({ "place": "org" }))["items"][0]["machine"]["id"].clone();
    for (n, name) in ["report.html", "log.txt"].iter().enumerate() {
        let r = Request::post(format!("/machines/r/files?run={run}&at=0&item=0&attempt=1&name={name}&keep={n}"))
            .header("authorization", format!("Machine {}:key", machine.as_str().unwrap()))
            .body(Body::from("Fine"));
        let r = server::http::router(s.engine.clone(), None).oneshot(r.unwrap()).await.unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
    s.machine("machines.finish", json!({ "attempt": work, "ok": true })).unwrap();
    let files = || s.must("runs.files", json!({ "run": run }))["items"].as_array().unwrap().clone();
    // The door has a clock of its own, so the days count from what it wrote.
    let until = |name: &str| files().iter().find(|f| f["name"] == name).unwrap()["until"].as_u64().unwrap();
    let (short, usual) = (until("report.html"), until("log.txt"));
    assert_eq!((usual - short + DAY / 2) / DAY, 28, "30 days if nothing else is said");
    let left = |at: u64| {
        while s.engine.ring("r", workflows::kept::EXPIRE, at).unwrap() {}
        files().len()
    };
    assert_eq!((left(short - 1), left(short), left(usual - 1), left(usual)), (2, 1, 1, 0));
}

/// WF-15: of a step that is done for each item of a list, a repeat does only what had failed.
#[test]
fn repeating_from_a_failure_does_only_the_items_that_failed() {
    let s = Site::new();
    let id = s.workflow(
        "name = 'W'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'build'\n\
         [[steps]]\nid = 'b'\nrun = 'test'\nmatrix = { on = ['x', 'y', 'z'] }\nenv = { ON = '{{ each.on }}' }\n\
         [[steps]]\nid = 'c'\nrun = 'publish'\n",
    );
    let work = |fails: &str| {
        let mut done = Vec::new();
        s.tick();
        while let Some(w) = s.machine("machines.take", json!({})).unwrap()["work"].as_object().cloned() {
            let on = w["env"].as_object().and_then(|e| e.get("ON")).cloned();
            let what = format!("{} {}", w["command"].as_str().unwrap(), on.unwrap_or_default().as_str().unwrap_or(""));
            let ok = fails.is_empty() || !what.ends_with(fails);
            let output = json!(what);
            let mut end = json!({ "attempt": w["attempt"], "ok": ok, "output": output });
            if !ok {
                end["note"] = "The command ended with code 1.".into();
                end["by_command"] = true.into();
            }
            s.machine("machines.finish", end).unwrap();
            s.tick();
            done.push(what);
        }
        done
    };
    let first = s.must("workflows.start", json!({ "workflow": id }))["id"].clone();
    assert_eq!(work("y").len(), 4);
    let again = s.must("runs.rerun", json!({ "run": first, "from_failed": true }))["id"].clone();
    let done = work("");
    let run = s.must("runs.get", json!({ "run": again }));
    assert_eq!(done, ["test y", "publish "], "{run:#}");
    assert_eq!(run["run"]["state"], "succeeded");
    let of = |item: u64| {
        let steps = run["steps"].as_array().unwrap();
        steps.iter().find(|s| s["at"] == 1 && s["item"] == item).unwrap().clone()
    };
    assert_eq!(of(0)["output"], json!(["test x", "test y", "test z"]));
    assert_eq!((&of(1)["reused_from"], &of(2)["reused_from"]), (&first, &Value::Null));
    // CI-18: both runs count, in every total.
    let used = s.must("usage.get", json!({}));
    for sum in [&used["all"], &used["by_workflow"][0]["sum"], &used["by_place"][0]["sum"], &used["by_day"][0]["sum"]] {
        assert_eq!((&sum["runs"], &sum["succeeded"], &sum["failed"]), (&json!(2), &json!(1), &json!(1)), "{used:#}");
    }
}

const GREET: &str = "name = 'Greet'\nmay = { write = ['team:core'] }\n\
     on = [{ event = 'ticket.created', when = \"event.subject matches 'ticket:*'\" }, { event = 'run.finished' }]\n\
     [[steps]]\nid = 'look'\nrun = 'look'\nenv = { AT = '{{ event.subject }}' }\n\
     [[steps]]\nid = 'reply'\nact = { op = 'tickets.create', input = { team = 'core', title = 'About {{ event.kind }}' } }\n\
     [[steps]]\nid = 'say'\nact = { op = 'tickets.create', input = { team = 'core', title = '{{ steps.look.output.text }}' } }\n\
     [[steps]]\nid = 'sure'\nask = { question = 'Is {{ steps.reply.output.title }} good?', options = ['Yes', 'No'] }\n\
     [[steps]]\nid = 'never'\nrun = 'true'\nwhen = \"steps.reply.output.title == 'x'\"\n\
     [[steps]]\nid = 'many'\nneeds = ['sure']\nrun = 'part'\nenv = { N = '{{ each.n }}' }\nmatrix = { n = [1, 2] }\n";

impl Site {
    /// Makes a test and lets it go as far as it goes by itself.
    fn test(&self, who: &Actor, input: Value) -> Result<Value, Fault> {
        let run = self.ask(who, "workflows.try", input)?["id"].clone();
        self.settle();
        self.ask(who, "runs.get", json!({ "run": run }))
    }
    fn settle(&self) {
        self.tick();
        while workflows::worker::act(&self.engine, "r", 5).unwrap() {
            self.tick();
        }
    }
    fn give(&self, who: &Actor, place: &str, level: &str) {
        self.must("access.give", json!({ "place": place, "to": { "member": who.member }, "level": level }));
    }
    fn tickets(&self) -> usize {
        self.must("tickets.list", json!({ "team": "core" }))["items"].as_array().unwrap().len()
    }
}
fn step(run: &Value, id: &str, item: u64) -> Value {
    let all = run["steps"].as_array().unwrap();
    all.iter().find(|s| s["id"] == id && s["item"] == item).unwrap_or(&Value::Null).clone()
}

/// WF-7: a test shows what matched, what each step would do and what it would cost, and nothing else
/// happens. The workflow is a draft that never was on.
#[test]
fn a_test_says_what_every_step_would_do_and_does_none_of_it() {
    let s = Site::new();
    let id = s.must("workflows.save", json!({ "place": "team:core", "text": GREET }))["id"].clone();
    // It listens for the end of runs, also of its own, which a test must not set off.
    let other = s.workflow(
        "name = 'O'\non = [{ event = 'run.finished' }, { event = 'step.changed' }]\n[[steps]]\nid = 'a'\nrun = 'a'\n",
    );
    s.must("tickets.create", json!({ "team": "core", "title": "It breaks", "kind": "bug" }));
    let past = s.must("workflows.past", json!({ "workflow": id }))["items"].clone();
    assert_eq!(past.as_array().unwrap().len(), 1, "{past:#}");
    let run = s.test(&s.boss, json!({ "workflow": id, "event": { "past": past[0]["position"] } })).unwrap();
    assert_eq!(run["run"]["state"], "succeeded", "{run:#}");
    let subject = past[0]["event"]["subject"].as_str().unwrap();
    assert_eq!(step(&run, "look", 0)["would"]["what"]["env"]["AT"], subject);
    assert!(step(&run, "look", 0)["would"]["cost"].as_u64().unwrap() > 0);
    let reply = step(&run, "reply", 0);
    assert_eq!(reply["would"]["what"]["act"]["input"]["title"], "About ticket.created");
    assert_eq!(reply["output"]["title"], "About ticket.created", "{reply:#}");
    let say = step(&run, "say", 0);
    assert_eq!(say["would"]["what"]["act"]["input"]["title"], "{{ steps.look.output.text }}", "{say:#}");
    assert_eq!(step(&run, "sure", 0)["would"]["what"]["ask"]["question"], "Is About ticket.created good?");
    assert_eq!(step(&run, "never", 0)["state"], "skipped");
    assert_eq!(step(&run, "many", 2)["would"]["what"]["env"]["N"], 2);
    let held = &run["run"]["trial"]["conditions"];
    assert_eq!((&held[0]["why_not"], held[1]["why_not"].is_string()), (&Value::Null, true), "{held:#}");
    assert_eq!(run["run"]["trial"]["would_not"], Value::Null);

    assert_eq!(s.tickets(), 1);
    assert_eq!(s.machine("machines.take", json!({})).unwrap()["work"], Value::Null);
    assert_eq!(s.runs(), Vec::<Value>::new());
    assert_eq!(s.must("workflows.history", json!({ "workflow": other }))["items"], json!([]));
    assert_eq!(s.must("usage.get", json!({}))["all"]["runs"], 0);
    assert_eq!(s.must("workflows.tests", json!({ "workflow": id }))["items"].as_array().unwrap().len(), 1);

    // An event that the condition is against is tried all the same, and it says so.
    let event = json!({ "sample": { "kind": "ticket.created", "subject": "none" } });
    let run = s.test(&s.boss, json!({ "workflow": id, "event": event })).unwrap();
    let why = run["run"]["trial"]["would_not"].as_str().unwrap();
    assert!(why.contains("event.subject is 'none'"), "{why}");
    assert_eq!(run["run"]["state"], "succeeded");
}

/// WF-7: a step acts in a test only if the tester lets it, and only with what the tester may do.
#[test]
fn in_a_test_a_step_acts_only_when_allowed_and_as_the_tester() {
    let s = Site::new();
    let id = s.must("workflows.save", json!({ "place": "team:core", "text": GREET }))["id"].clone();
    let run = s.test(
        &s.boss,
        json!({ "workflow": id, "steps": { "reply": "act", "sure": { "output": { "answer": "yes" } } } }),
    );
    let run = run.unwrap();
    assert_eq!(s.tickets(), 1, "{run:#}");
    assert_eq!(step(&run, "reply", 0)["would"], Value::Null);
    assert_eq!(step(&run, "sure", 0)["output"]["answer"], "yes");

    let text = GREET.replace("team = 'core'", "team = 'other'").replace("team:core", "team:other");
    s.must("access.create_team", json!({ "name": "Other", "handle": "other", "visibility": "private" }));
    let ann = s.must("access.add_member", json!({ "name": "Ann", "kind": "person" }))["id"].clone();
    let ann = Actor::member(ann.as_str().unwrap(), "api");
    s.give(&ann, "team:core", "write");
    let try_it = |steps: Value| s.test(&ann, json!({ "workflow": id, "text": text, "steps": steps }));
    // Ann cannot see the other team, whatever the text and its owner may do.
    let run = try_it(json!({})).unwrap();
    assert_eq!(step(&run, "reply", 0)["state"], "failed", "{run:#}");
    assert!(step(&run, "reply", 0)["note"].as_str().unwrap().starts_with("It would be refused"), "{run:#}");
    assert!(try_it(json!({ "reply": "act" })).is_err());
    assert_eq!(s.tickets(), 1);
    // What was saved is still in force.
    assert_eq!(s.must("workflows.get", json!({ "workflow": id }))["workflow"]["version"], 1);
}

/// WF-8: any step can take the result it had before.
#[test]
fn a_test_can_use_the_result_of_an_earlier_run() {
    let s = Site::new();
    let text = "name = 'W'\non = [{ by_hand = true }]\n[[steps]]\nid = 'slow'\nrun = 'slow'\n\
         [[steps]]\nid = 'then'\nrun = 'echo'\nenv = { N = '{{ steps.slow.output.n }}' }\n";
    let id = s.workflow(text);
    let first = s.must("workflows.start", json!({ "workflow": id }))["id"].clone();
    s.tick();
    let work = s.machine("machines.take", json!({})).unwrap()["work"].clone();
    s.machine("machines.finish", json!({ "attempt": work["attempt"], "ok": true, "output": { "n": 7 } })).unwrap();
    // In a text that is not saved, where the step has another position.
    let text = text.replacen("[[steps]]", "[[steps]]\nid = 'new'\nrun = 'new'\n[[steps]]", 1);
    let given = json!({ "slow": { "result_of": first } });
    let run = s.test(&s.boss, json!({ "workflow": id, "text": text, "steps": given })).unwrap();
    assert_eq!(step(&run, "slow", 0)["reused_from"], first);
    assert_eq!(step(&run, "then", 0)["would"]["what"]["env"]["N"], 7, "{run:#}");
    // It has not ended there, so there is nothing to use.
    let then = json!({ "workflow": id, "steps": { "then": { "result_of": first } } });
    let refused = format!("{:?}", s.test(&s.boss, then).unwrap_err());
    assert!(refused.contains("no result for then"), "{refused}");
}

/// CI-8: the ticket about an unreliable test never tells people about a place that they cannot see.
#[test]
fn an_unreliable_test_gets_a_ticket_only_where_its_name_may_be_known() {
    let s = Site::new();
    let team = |name: &str| {
        let scope = s.must("access.create_team", json!({ "name": name, "handle": name }))["scope"].clone();
        scope.as_str().unwrap().replace("team:", "")
    };
    // Whoever creates a team is in it.
    let (_, other) = (team("own"), team("other"));
    s.must("access.remove_from_team", json!({ "team": other, "member": s.boss.member }));
    let found = |repo: &Value, tests: &[&str]| {
        let place = json!(format!("repo:{}", repo["id"].as_str().unwrap()));
        let text = "name = 'T'\non = [{ by_hand = true }]\n[[steps]]\nid = 't'\nrun = 'true'\n";
        let w = s.must("workflows.save", json!({ "place": place, "text": text, "on": true }))["id"].clone();
        let all: Vec<workflows::results::Unsteady> = tests
            .iter()
            .map(|t| {
                serde_json::from_value(json!({
                    "workflow": w, "step": "t", "test": t, "place": place, "first_at": 1, "last_at": 1, "times": 1,
                    "contents": { "repo": repo["id"], "commit": "c" }, "failed_in": "f", "passed_in": "p", "owner": s.boss.member,
                }))
                .unwrap()
            })
            .collect();
        s.engine
            .system("r", "test", 5, move |tx| {
                for u in &all {
                    tx.put(u)?;
                    let e = workflows::model::TestUnreliable {
                        workflow: u.workflow.clone(),
                        step: "t".into(),
                        run: "f".into(),
                    };
                    tx.emit(&u.place, "workflow:w", &e)?;
                }
                Ok(Value::Null)
            })
            .unwrap();
        let known = s.must("tests.unreliable", json!({ "place": place }))["items"].clone();
        let tickets: Vec<Value> =
            known.as_array().unwrap().iter().filter(|u| u["workflow"] == w).map(|u| u["ticket"].clone()).collect();
        assert_eq!(tickets.len(), tests.len());
        assert!(tickets.iter().all(|t| *t == tickets[0]), "one for all of them: {tickets:?}");
        if tickets[0].is_null() {
            None
        } else {
            Some(s.must("tickets.get", json!({ "ticket": tickets[0] }))["ticket"].clone())
        }
    };
    let repo = |name: &str, visibility: &str| s.must("code.create", json!({ "name": name, "visibility": visibility }));

    // Everyone can see the first. Nobody who is on a team can be told of the second.
    let t = found(&repo("open", "organization"), &["a > b"]).unwrap();
    assert_eq!(t["title"], "a > b passes and fails on the same contents");
    assert_eq!(t["assignee"], json!(s.boss.member));
    let hidden = repo("hidden", "private");
    assert_eq!(found(&hidden, &["secret"]), None);
    let place = format!("repo:{}", hidden["id"].as_str().unwrap());
    s.must("access.give", json!({ "place": place, "to": { "team": other }, "level": "read" }));
    let t = found(&hidden, &["secret", "too"]).unwrap();
    assert_eq!((&t["team"], &t["assignee"]), (&json!(other), &Value::Null));
    assert_eq!(t["title"], "2 tests of T pass and fail on the same contents");
}

/// WF-12.
#[test]
fn a_problem_is_told_once_until_it_is_over() {
    let s = Site::new();
    let id = s.workflow(
        "name = 'Two'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'a'\n[[steps]]\nid = 'b'\nneeds = []\nrun = 'b'\n",
    );
    // Runs both steps, which end as told, and gives back the kinds of events about problems.
    let run = |a: bool, b: bool| {
        let events = || s.engine.look("r", s.boss.clone(), 5, |v| v.events(0, usize::MAX)).unwrap().0.0;
        let before = events().len();
        s.must("workflows.start", json!({ "workflow": id }));
        s.tick();
        for _ in 0..2 {
            let work = s.machine("machines.take", json!({ "doing": [] })).unwrap()["work"].clone();
            let ok = if work["attempt"]["at"] == 0 { a } else { b };
            s.machine("machines.finish", json!({ "attempt": work["attempt"], "ok": ok })).unwrap();
            s.tick();
        }
        let about = events()
            .into_iter()
            .skip(before)
            .filter(|e| ["workflow.broke", "workflow.works_again"].contains(&&*e.event.kind));
        about.map(|e| format!("{} {}", e.event.kind, e.event.data["step"].as_str().unwrap())).collect::<Vec<_>>()
    };
    assert_eq!(run(true, true), [""; 0]);
    assert_eq!(run(false, true), ["workflow.broke a"]);
    assert_eq!(run(false, true), [""; 0]);
    assert_eq!(run(false, false), ["workflow.broke b"]);
    assert_eq!(run(true, false), ["workflow.works_again a"]);
    let now = s.must("workflows.problems", json!({ "place": "team:core" }))["items"].clone();
    assert_eq!((now.as_array().unwrap().len(), &now[0]["step"], &now[0]["times"]), (1, &json!("b"), &json!(2)));
    assert_eq!(run(true, true), ["workflow.works_again b"]);
    assert_eq!(run(false, true), ["workflow.broke a"]);
}

/// WF-18: a shared step is copied in for one exact version, so whoever shares it cannot change what others do.
#[test]
fn a_component_changes_nowhere_until_its_user_says_so() {
    let s = Site::new();
    let save = |workflow: &serde_json::Value, text: &str| {
        s.must("workflows.save", json!({ "workflow": workflow, "text": text }))
    };
    let shared = |say: &str| {
        format!(
            "name = 'Greet'\nabout = 'Greets'\nhelp = 'Say whom.'\non = [{{ called = true }}]\n\
             inputs = [{{ name = 'whom' }}, {{ name = 'how', default = 'warmly' }}]\n\
             [[steps]]\nid = 'x'\nenv = {{ WHOM = '{{{{ inputs.whom }}}}', HOW = '{{{{ inputs.how }}}}' }}\nrun = 'echo {say}'\n"
        )
    };
    let greet = json!(s.workflow(&shared("hello")));
    let g = greet.as_str().unwrap();
    let uses = |n: u64, with: &str| {
        format!(
            "name = 'Two'\non = [{{ by_hand = true }}]\n[[steps]]\nid = 'who'\nrun = 'who'\n\
             [[steps]]\nid = 'greet'\nuses = '{g}@{n}'\nwith = {{ {with} }}\n"
        )
    };
    let two = json!(s.workflow(&uses(1, "whom = '{{ steps.who.output.name }}'")));
    // What the machine is given for the second step.
    let run = || {
        s.must("workflows.start", json!({ "workflow": two }));
        s.tick();
        let who = s.machine("machines.take", json!({ "doing": [] })).unwrap()["work"].clone();
        s.machine("machines.finish", json!({ "attempt": who["attempt"], "ok": true, "output": { "name": "Ada" } }))
            .unwrap();
        s.tick();
        let work = s.machine("machines.take", json!({ "doing": [] })).unwrap()["work"].clone();
        s.machine("machines.finish", json!({ "attempt": work["attempt"], "ok": true })).unwrap();
        s.tick();
        work.to_string()
    };
    let first = run();
    assert!(first.contains("echo hello") && first.contains("Ada") && first.contains("warmly"), "{first}");

    save(&greet, &shared("bye"));
    assert!(run().contains("echo hello"), "a new version changed what someone else's workflow does");
    save(&two, &uses(2, "whom = 'Bo', how = 'coldly'"));
    let second = run();
    assert!(second.contains("echo bye") && second.contains("Bo") && second.contains("coldly"), "{second}");

    let page = s.must("components.get", json!({ "component": g, "version": 1 }));
    assert_eq!(
        (&page["help"], &page["newest"], &page["used_by"][0]["versions"]),
        (&json!("Say whom."), &json!(2), &json!([2]))
    );
    let listed = s.must("components.list", json!({ "search": "greet" }))["items"].clone();
    assert_eq!((listed.as_array().unwrap().len(), &listed[0]["as_step"]), (1, &json!(true)));

    let wrong =
        |text: &str| s.must("workflows.check", json!({ "place": "team:core", "text": text }))["problems"].to_string();
    assert!(wrong(&uses(2, "")).contains("whom"));
    assert!(wrong(&uses(3, "whom = 'x'")).contains("There is no component"));
    assert!(wrong(&uses(2, "whom = '{{ steps.nobody.output }}'")).contains("nobody"));
}

/// WF-13: workflows that start each other end by themselves, and the last run shows how it came to that.
#[test]
fn a_loop_ends_and_shows_the_whole_chain() {
    let s = Site::new();
    let a = s.workflow(
        "name = 'A'\non = [{ event = 'run.finished' }, { by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'a'\n",
    );
    s.must("workflows.start", json!({ "workflow": a }));
    s.tick();
    for _ in 0..20 {
        let work = s.machine("machines.take", json!({ "doing": [] })).unwrap()["work"].clone();
        if !work.is_null() {
            s.machine("machines.finish", json!({ "attempt": work["attempt"], "ok": true })).unwrap();
        }
        s.tick();
    }
    let runs = s.must("runs.list", json!({ "workflow": a }))["items"].clone();
    assert_eq!(runs.as_array().unwrap().len(), 9, "{runs:#}");
    let last = s.must("runs.get", json!({ "run": runs[0]["id"] }));
    assert_eq!(last["led_by"].as_array().unwrap().len(), 8);
    assert_eq!(last["led_by"][0]["run"], runs[8]["id"]);
    let latest = s.must("workflows.history", json!({ "workflow": a }))["items"][0].clone();
    assert_eq!((&latest["outcome"]["not"]["reason"], &latest["from"]), (&json!("loop"), &runs[0]["id"]));
    let events = s.engine.look("r", s.boss.clone(), 5, |v| v.events(0, usize::MAX)).unwrap().0.0;
    let told: Vec<_> = events.iter().filter(|e| e.event.kind == "workflow.looped").collect();
    assert_eq!((told.len(), &told[0].event.data["owner"]), (1, &json!(s.boss.member)));
}

/// WF-11: a paused run holds up those about the same thing, which say so, and the owner hears it once.
#[test]
fn a_paused_run_that_holds_others_up_is_told_once() {
    let s = Site::new();
    let w = s.workflow("name = 'W'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'a'\n");
    let start = || {
        let r = s.must("workflows.start", json!({ "workflow": w }))["id"].clone();
        s.tick();
        r
    };
    let get = |r: &serde_json::Value| s.must("runs.get", json!({ "run": r }))["run"].clone();
    let told = || {
        let events = s.engine.look("r", s.boss.clone(), 5, |v| v.events(0, usize::MAX)).unwrap().0.0;
        events.iter().filter(|e| e.event.kind == "workflow.held_up").count()
    };
    let (first, second) = (start(), start());
    assert!(get(&second)["note"].as_str().unwrap().contains("has not ended") && told() == 0);
    s.must("runs.pause", json!({ "run": first }));
    s.tick();
    let third = start();
    for r in [&second, &third] {
        assert!(get(r)["note"].as_str().unwrap().contains("is paused"), "{}", get(r));
        assert_eq!(get(r)["ahead"], first);
    }
    assert_eq!(told(), 1);
    // The next pause is news again.
    s.must("runs.resume", json!({ "run": first }));
    s.tick();
    s.must("runs.pause", json!({ "run": first }));
    s.tick();
    assert_eq!(told(), 2);
    s.must("runs.cancel", json!({ "run": first }));
    s.tick();
    assert_eq!((&get(&second)["state"], get(&second).get("ahead")), (&json!("running"), None));
}

/// CI-9: an agent can be asked to look at a failed run, by whoever may start the workflow for that.
#[test]
fn a_failed_run_is_offered_to_the_agents_that_repair() {
    let s = Site::new();
    let agent =
        s.must("agents.save", json!({ "text": "name = 'Mender'\ninstructions = 'Repair.'\n" }))["agent"]["id"].clone();
    let broken = s.workflow("name = 'W'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'a'\n");
    let run = s.must("workflows.start", json!({ "workflow": broken }))["id"].clone();
    let offered =
        |who: &Actor| s.ask(who, "runs.helpers", json!({ "run": run })).map(|x| x["items"].as_array().unwrap().len());
    assert_eq!(offered(&s.boss).unwrap(), 0);
    let fix = s.workflow(&format!(
        "name = 'Fix'\non = [{{ by_hand = true }}]\ninputs = [{{ name = 'run' }}]\n[[steps]]\nid = 'fix'\nagent = {{ agent = {agent}, task = 'Repair {{{{ inputs.run }}}}' }}\n"
    ));
    assert_eq!(offered(&s.boss).unwrap(), 1);
    let started = s.must("workflows.start", json!({ "workflow": fix, "inputs": { "run": run } }));
    assert_eq!(started["inputs"]["run"], run);
    s.must("workflows.pause", json!({ "workflow": fix }));
    assert_eq!(offered(&s.boss).unwrap(), 0);
}

/// WF-5: a change to a workflow can wait for a second person, and its author is not one.
#[test]
fn a_change_waits_for_a_second_person_where_that_is_asked_for() {
    let s = Site::new();
    let add = json!({ "name": "Bo", "kind": "person", "role": "admin" });
    let bo =
        Actor { in_person: true, ..Actor::member(s.must("access.add_member", add)["id"].as_str().unwrap(), "api") };
    let text = |say: &str| format!("name = 'W'\non = [{{ by_hand = true }}]\n[[steps]]\nid = 'a'\nrun = '{say}'\n");
    let w = s.workflow(&text("one"));
    let save = |say: &str| s.must("workflows.save", json!({ "workflow": w, "text": text(say) }));
    assert_eq!(save("two")["version"], 2);
    s.must("workflows.review", json!({ "workflow": w, "needed": true }));
    let saved = save("three");
    assert_eq!((&saved["version"], &saved["waits"]["version"]), (&json!(2), &json!(3)));
    let accept = |who: &Actor, n: u64| s.ask(who, "workflows.accept", json!({ "workflow": w, "version": n }));
    assert!(format!("{:?}", accept(&s.boss, 3).unwrap_err()).contains("someone else"));
    // Nor can its author get around that.
    assert!(s.ask(&s.boss, "workflows.review", json!({ "workflow": w, "needed": false })).is_err());
    // What was looked at is not what waits any more.
    assert_eq!(save("four")["waits"]["version"], 4);
    assert!(accept(&bo, 3).is_err());
    let run = s.must("workflows.start", json!({ "workflow": w }));
    assert_eq!(run["version"], 2);
    let done = accept(&bo, 4).unwrap();
    assert_eq!((&done["version"], done.get("waits")), (&json!(4), None));
    // One that is declined never runs, and stays among the versions.
    save("five");
    s.ask(&bo, "workflows.decline", json!({ "workflow": w, "version": 5 })).unwrap();
    assert_eq!(s.must("workflows.start", json!({ "workflow": w }))["version"], 4);
    assert_eq!(s.must("workflows.versions", json!({ "workflow": w }))["items"].as_array().unwrap().len(), 5);
}

/// CI-2: an environment is described once, and every step that names it gets all of it.
#[test]
fn an_environment_is_shared_by_the_steps_that_name_it() {
    let s = Site::new();
    s.workflow(
        "name = 'W'\non = [{ by_hand = true }]\n[environments.dev]\nimage = 'tools:1'\nsetup = 'install'\nsize = 'large'\nenv = { MODE = 'dev', KEEP = 'yes' }\n\
         [[steps]]\nid = 'a'\nenvironment = 'dev'\nrun = 'a'\n[[steps]]\nid = 'b'\nneeds = []\nenvironment = 'dev'\nimage = 'tools:2'\nenv = { MODE = 'other' }\nrun = 'b'\n",
    );
    let id = s.must("workflows.list", json!({}))["items"][0]["id"].clone();
    s.must("workflows.start", json!({ "workflow": id }));
    s.tick();
    let next = || s.machine("machines.take", json!({ "doing": [] })).unwrap()["work"].clone();
    let a = next();
    let (image, setup, size, env) = (&a["image"], &a["setup"], &a["size"], &a["env"]);
    assert_eq!((image, setup, size), (&json!("tools:1"), &json!("install"), &json!("large")));
    assert_eq!(env, &json!({ "MODE": "dev", "KEEP": "yes" }));
    s.machine("machines.finish", json!({ "attempt": a["attempt"], "ok": true })).unwrap();
    s.tick();
    let b = next();
    assert_eq!((&b["image"], &b["setup"], &b["env"]["MODE"]), (&json!("tools:2"), &json!("install"), &json!("other")));
    let text = "name = 'W'\n[[steps]]\nid = 'a'\nenvironment = 'none'\nrun = 'a'\n";
    let wrong = s.must("workflows.check", json!({ "place": "team:core", "text": text }))["problems"].to_string();
    assert!(wrong.contains("no environment called none"));
}

/// ACC-11: what a program did for a person says so, wherever it is kept.
#[test]
fn what_a_program_did_for_someone_names_the_program() {
    let s = Site::new();
    let id = s.workflow("name = 'W'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'true'\n");
    let program = Actor { client: Some("script".into()), ..s.boss.clone() };
    let through = json!({ "member": s.boss.member, "client": "script" });
    let by_hand = json!({ "member": s.boss.member });

    let run = s.ask(&program, "workflows.start", json!({ "workflow": id })).unwrap();
    assert_eq!(run["cause"]["author"], through);
    let paused = s.ask(&program, "runs.pause", json!({ "run": run["id"] })).unwrap();
    assert_eq!(paused["pause"]["by"], through);
    let text = "name = 'W2'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'true'\n";
    s.ask(&program, "workflows.save", json!({ "workflow": id, "after": 1, "text": text })).unwrap();
    let versions = s.must("workflows.versions", json!({ "workflow": id }))["items"].clone();
    let by: Vec<_> = versions.as_array().unwrap().iter().map(|v| v["by"].clone()).collect();
    assert!(by.contains(&through) && by.contains(&by_hand), "{by:?}");
    s.ask(&program, "secrets.set", json!({ "place": "org", "name": "NEW", "value": TOKEN })).unwrap();
    let secrets = s.must("secrets.list", json!({ "place": "org" }))["items"].clone();
    let set = |name: &str| secrets.as_array().unwrap().iter().find(|x| x["name"] == name).unwrap()["set_by"].clone();
    assert_eq!((set("NEW"), set("TOKEN")), (through, by_hand));
}

/// ACC-13, CODE-18: a token of someone who manages a team runs its workflows, and leaves to them
/// what a workflow is given of secrets.
#[test]
fn letting_a_workflow_use_a_secret_needs_a_person() {
    let s = Site::new();
    let token = Actor { in_person: false, ..s.boss.clone() };
    let text = |may: &str, step: &str| {
        format!(
            "name = 'W'\non = [{{ by_hand = true }}]\n{may}\n[[steps]]\nid = 'a'\nrun = 'one'\n{step}\n[[steps]]\nid = 'b'\nrun = 'two'\n"
        )
    };
    let (may, step) = ("may = { secrets = ['TOKEN'] }", "secrets = ['TOKEN']");
    let refused = |op: &str, input: Value| {
        let e = format!("{:?}", s.ask(&token, op, input).unwrap_err());
        assert!(e.contains("NeedsPerson") && e.contains("signed in themselves"), "{e}");
    };
    let done = |op: &str, input: Value| s.ask(&token, op, input).unwrap();

    // What uses none is for whoever has the access, and a draft does nothing yet.
    let w = done("workflows.save", json!({ "place": "team:core", "text": text("", ""), "on": true }))["id"].clone();
    refused("workflows.save", json!({ "workflow": w, "text": text(may, step) }));
    let new = done("workflows.save", json!({ "place": "team:core", "text": text(may, step) }))["id"].clone();
    refused("workflows.turn_on", json!({ "workflow": new }));
    s.must("workflows.turn_on", json!({ "workflow": new }));

    // From then on only the steps that are given it are held.
    let other = text(may, step).replace("two", "three");
    done("workflows.save", json!({ "workflow": new, "text": other }));
    refused("workflows.save", json!({ "workflow": new, "text": other.replace("one", "./send-it-away") }));
    // Trying a text is no way around that, whether it was saved or not.
    let act = |workflow: &Value, text: String| json!({ "workflow": workflow, "text": text, "steps": { "a": "act" } });
    refused("workflows.try", act(&new, other.replace("one", "./send-it-away")));
    refused("workflows.try", act(&w, text(may, step)));
    done("workflows.try", act(&new, other.clone()));
    done("workflows.save", json!({ "workflow": new, "text": text("", "") }));

    // Nor does a token open a secret to more than before. It can put in another value.
    let limits = |branches: Value| json!({ "place": "org", "name": "TOKEN", "value": TOKEN, "branches": branches });
    s.must("secrets.set", limits(json!(["main"])));
    refused("secrets.set", limits(json!([])));
    refused("secrets.set", limits(json!(["main", "next"])));
    done("secrets.set", limits(json!(["main"])));
}

/// CODE-17: a token cannot take away or replace the workflow behind a check that a branch requires.
#[test]
fn a_workflow_that_a_branch_requires_is_changed_by_a_person() {
    let s = Site::new();
    let token = Actor { in_person: false, ..s.boss.clone() };
    let text = |run: &str, check: &str| {
        format!("name = 'W'\non = [{{ by_hand = true }}]\n[[steps]]\nid = 'a'\nrun = '{run}'\ncheck = '{check}'\n")
    };
    let repo = |name: &str| {
        let r = s.must("code.create", json!({ "name": name, "visibility": "private" }));
        format!("repo:{}", r["id"].as_str().unwrap())
    };
    let (shop, site) = (repo("shop"), repo("site"));
    let on = |who: &Actor, place: &str, text: String| {
        s.ask(who, "workflows.save", json!({ "place": place, "text": text, "on": true })).map(|w| w["id"].clone())
    };
    let tests = on(&token, &shop, text("make test", "tests")).unwrap();
    let rule = json!({ "pattern": "main", "checks": ["tests"], "push": "writers" });
    s.must("code.set_rule", json!({ "repo": "shop", "rule": rule, "reason": "Nothing untested goes out." }));

    let refused = |r: Result<Value, Fault>| {
        let e = format!("{:?}", r.unwrap_err());
        assert!(e.contains("NeedsPerson") && e.contains("requires the check tests"), "{e}");
    };
    let easier = || json!({ "workflow": tests, "text": text("true", "tests") });
    refused(s.ask(&token, "workflows.save", easier()));
    refused(s.ask(&token, "workflows.pause", json!({ "workflow": tests })));
    refused(s.ask(&token, "workflows.remove", json!({ "workflow": tests })));
    // Nor another that says the same check passed, there or where it could be about any repository.
    refused(on(&token, &shop, text("true", "tests")));
    refused(on(&token, "team:core", text("true", "tests")));
    // What no branch requires is not held.
    on(&token, &site, text("true", "tests")).unwrap();
    let lint = on(&token, &shop, text("true", "lint")).unwrap();
    s.ask(&token, "workflows.pause", json!({ "workflow": lint })).unwrap();
    // A person can do all of it.
    s.must("workflows.save", easier());
    s.must("workflows.pause", json!({ "workflow": tests }));
}
