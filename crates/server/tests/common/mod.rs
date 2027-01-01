//! One organization behind the real routes, and the same request sent by each of them.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dead_code)]
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use files::store::Files;
use kernel::Engine;
use kernel::log::{LogRecord, sha256_hex};
use kernel::store::{MemStore, Store};
use serde_json::{Value, json};
use server::http;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tower::ServiceExt;
use workflows::vault::Vault;

pub const NEW: &str = "2026-07-28";
pub const OLD: &str = "2025-11-25";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Api,
    Web,
    Mcp,
    OlderMcp,
}
pub const WAYS: [Way; 4] = [Way::Api, Way::Web, Way::Mcp, Way::OlderMcp];

/// How a change is to be made.
#[derive(Clone, Default, Debug)]
pub struct How {
    pub key: Option<String>,
    pub expect: Option<(String, u64)>,
    pub preview: bool,
}

pub struct Side {
    pub engine: Arc<Engine>,
    pub store: Arc<MemStore>,
    pub router: Router,
    pub clock: Arc<AtomicU64>,
}

/// What says that a person or a program did it, or is worked out from that: what people wrote counts
/// for more in what is worth reading. `_answers`, `_new_for_you` and `_next` are what only MCP adds, see
/// `Side::hears`.
const DIFFERS: [&str; 17] = [
    "_next",
    "_new_for_you",
    "_answers",
    "client",
    "client_name",
    "automatic",
    "by_person",
    "last_by_person",
    "still_checked",
    "from_people",
    "highlights",
    "looked",
    "looks",
    "unseen",
    "written_by",
    "device",
    "this",
];

/// An answer without what may differ: the route, and what it says of the program or device
/// it was done with. A person in a browser acts themselves, and a token is a program acting
/// for them (ACC-5).
pub fn whoever_carried_it(answer: &Value) -> Value {
    fn without(v: Value) -> Value {
        match v {
            Value::Object(o) => {
                // Whoever wrote in a browser waits for an answer. A program that wrote for them does not.
                let of_talk = o.get("kind").is_some_and(|k| k == "conversation");
                // A person stands for a document, and what a program said for them does not count.
                let of_document = o.get("subject").and_then(Value::as_str).is_some_and(|s| s.starts_with("document:"));
                let differs =
                    |k: &str| DIFFERS.contains(&k) || (of_talk && k == "holds_up") || (of_document && k == "stands");
                o.into_iter().filter(|(k, _)| !differs(k)).map(|(k, v)| (k, without(v))).collect()
            }
            Value::Array(a) => a.into_iter().filter(|x| !is_for_a_program(x)).map(without).collect(),
            Value::String(s) => Value::String(who_took_it(s)),
            other => other,
        }
    }
    without(sim::inputs::whatever_the_route(answer))
}

/// The end of a goal is asked about in the inbox if only a program said it, and not if a person did in a browser.
pub fn is_for_a_program(need: &Value) -> bool {
    need["what"].as_str().is_some_and(|w| w.ends_with(", and no person has said so."))
}

/// A refusal says who took access away and with which program, "Owner, through First sign-in, took
/// it away" (FAC-28), and there is no program behind what a person did in a browser.
fn who_took_it(said: String) -> String {
    let Some((who, rest)) = said.split_once(", through ") else { return said };
    match rest.split_once(", took ") {
        Some((_program, what)) => format!("{who} took {what}"),
        None => said,
    }
}

/// The secret of a member's token, by name.
pub fn secret(name: &str) -> String {
    format!("secret-of-{name}")
}

/// What the browser of a signed-in person sends, by name.
pub fn session(name: &str) -> String {
    format!("session-of-{name}")
}

impl Side {
    /// `owner`, `guest` and `agent` each have a token, the first two are also signed in in a
    /// browser, and there is a team called core.
    pub async fn new() -> Self {
        Self::with(()).await
    }
    /// The same with a service of the caller's.
    pub async fn with<S: Send + Sync + 'static>(service: S) -> Self {
        let store = Arc::new(MemStore::default());
        let vault = Vault::new(vec![[7; 32]]).unwrap();
        let mirroring = code::mirror::Mirroring { seals: Arc::new(server::mirror::Sealed(vault.clone())), local: true };
        let engine = app::engine(store.clone(), Files::memory());
        let engine = Arc::new(engine.with(vault).with(mirroring).with(service));
        let clock = Arc::new(AtomicU64::new(1000));
        let time = clock.clone();
        let router = http::router_at(engine.clone(), Arc::new(move || time.load(Ordering::SeqCst)), None);
        let hash = sha256_hex(secret("owner").as_bytes());
        engine
            .system("r", "org.found", 1000, move |tx| {
                Ok(access::found(tx, "r", "Owner", access::members::Founder::Token(hash))?.id.into())
            })
            .unwrap();
        let s = Side { engine, store, router, clock };
        s.must("access.create_team", json!({ "name": "Core", "handle": "core" })).await;
        for (name, kind, role) in [("guest", "person", "guest"), ("agent", "agent", "member")] {
            let m = s.must("access.add_member", json!({ "name": name, "kind": kind, "role": role })).await;
            let hash = sha256_hex(secret(name).as_bytes());
            s.engine
                .system("r", "test.token", 1000, move |tx| {
                    tx.put(&kernel::Token {
                        hash,
                        member: m["id"].as_str().unwrap().into(),
                        name: "test".into(),
                        caps: vec![],
                        expires: None,
                        created: 1000,
                        last_used: None,
                        made_by: None,
                        for_run: None,
                        connection: None,
                        may_end: false,
                    })?;
                    Ok(Value::Null)
                })
                .unwrap();
        }
        for name in ["Owner", "guest"] {
            sim::accounts::account(&s.engine, "r", name, 1000);
        }
        s.sign_browsers_in();
        s
    }
    /// The owner and the guest are signed in, each in a browser.
    ///
    /// It is a while since they confirmed that it is them: a program with a token cannot do that at
    /// all, and everything else has to be the same for both. The browser was last used in the year
    /// 2100, so that using it now is not written down.
    pub fn sign_browsers_in(&self) {
        for who in ["owner", "guest"] {
            let signed_in = access::account::model::Session {
                hash: sha256_hex(session(who).as_bytes()),
                account: format!("account-of-{who}"),
                device: "Test browser".into(),
                created: 1000,
                last_used: 4_102_444_800_000,
                confirmed: 0,
                only: None,
                vouched: BTreeMap::new(),
            };
            let put = move |tx: &mut kernel::Tx| tx.put(&signed_in).map(|()| Value::Null);
            self.engine.system(kernel::op::ACCOUNTS, "test.session", 1000, put).unwrap();
        }
    }
    /// Makes a few things that others need before they can be done at all: most of what there is
    /// to do about a run or an address cannot happen before there is one.
    pub async fn begin(&self, seen: &mut sim::inputs::Seen) {
        // Without its secret, because only a person who has just shown that it is them can allow that.
        let text = sim::inputs::WORKFLOW.replace(r#", secrets = ["NPM_TOKEN"]"#, "");
        assert_ne!(text, sim::inputs::WORKFLOW);
        let flow = json!({ "place": "team:core", "text": text });
        let secret = json!({ "place": "team:core", "name": "NPM_TOKEN", "value": "npm_0123456789" });
        let site = json!({ "name": "Site", "url": "https://example.com/plumbline" });
        let agent = json!({ "text": sim::inputs::AGENT });
        let mut made = Vec::new();
        let first =
            [("secrets.set", secret), ("workflows.save", flow), ("outgoing.create", site), ("agents.save", agent)];
        for (op, input) in first {
            made.push((op, self.must(op, input).await));
        }
        let flow = json!({ "workflow": made[1].1["id"] });
        for op in ["workflows.turn_on", "workflows.start"] {
            made.push((op, self.must(op, flow.clone()).await));
        }
        made.push(("code.create", self.must("code.create", json!({ "name": "site" })).await));
        let mut from = Value::Null;
        for (path, branch) in [("README.md", Value::Null), ("next.md", json!("next"))] {
            let change = json!({ "do": "add", "path": path, "text": "# Site\n" });
            let edit =
                json!({ "repo": "site", "from": from, "new_branch": branch, "message": "Begin", "changes": [change] });
            let done = self.must("code.edit", edit).await;
            from = done["commit"].clone();
            made.push(("code.edit", done));
        }
        for (field, text) in [("repo", "site"), ("branch", "main"), ("branch", "next")] {
            seen.add(field, text);
        }
        for title in ["One", "Two"] {
            let ticket = json!({ "team": "core", "title": title });
            made.push(("tickets.create", self.must("tickets.create", ticket).await));
        }
        let project = json!({ "name": "Shop", "teams": ["core"] });
        made.push(("projects.create", self.must("projects.create", project).await));
        let place = json!({ "team": "core", "title": "Plan", "text": "First this, then that." });
        made.push(("documents.create", self.must("documents.create", place).await));
        // A repository with something in it, and changes that wait to go in.
        made.push(("code.create", self.must("code.create", json!({ "name": "web" })).await));
        let edit = |way: &str, text: &str| json!([{ "do": way, "path": "a.txt", "text": text }]);
        let first = json!({ "repo": "web", "message": "Begin", "changes": edit("add", "one\n") });
        let first = self.must("code.edit", first).await;
        for branch in ["next", "later"] {
            let change = json!({ "repo": "web", "from": first["commit"], "new_branch": branch, "message": "Go on", "changes": edit("write", branch) });
            made.push(("code.edit", self.must("code.edit", change).await));
            let ask = json!({ "repo": "web", "branch": branch, "title": "Go on", "description": "To see it move" });
            made.push(("pulls.create", self.must("pulls.create", ask).await));
        }
        // A rule that someone proposed, and a comment that waits for an answer.
        let input = json!({ "repo": "web", "rule": { "pattern": "main", "approvals": 1 } });
        let rule = json!({ "op": "code.set_rule", "input": input, "reason": "Someone reads what goes in." });
        made.push(("rules.propose", self.must("rules.propose", rule).await));
        let document = made.iter().find(|(op, _)| *op == "documents.create").unwrap().1["id"].clone();
        let comment = json!({ "document": document, "text": "Why in this order?" });
        made.push(("documents.comment", self.must("documents.comment", comment).await));
        // And what only few inputs would make.
        let picture = json!({ "name": "wave", "base64": "iVBORw0KGgo=" });
        made.push(("chat.add_emoji", self.must("chat.add_emoji", picture).await));
        let service = json!({ "service": "gitlab", "name": "Elsewhere", "key": "glpat-0123456789" });
        made.push(("connections.connect", self.must("connections.connect", service).await));
        let open = json!({ "name": "kite", "visibility": "public" });
        made.push(("code.create", self.must("code.create", open).await));
        self.must("questions.set_place", json!({ "repo": "kite", "open": true })).await;
        let question = json!({ "repo": "kite", "title": "Why does it not fly?", "text": "There is wind." });
        made.push(("questions.ask", self.must("questions.ask", question).await));
        for (op, answer) in made {
            seen.learn_from(op, &Value::from(self.engine.registry().ops[op].output.clone()), &answer);
        }
        seen.add("repo", "web");
        seen.stay();
    }
    async fn must(&self, op: &str, input: Value) -> Value {
        self.ask(Way::Api, "owner", op, &input, &How::default()).await.unwrap()
    }

    pub async fn router_send(&self, request: Request<Body>) -> axum::response::Response {
        self.router.clone().oneshot(request).await.unwrap()
    }
    pub async fn send(&self, request: Request<Body>) -> (StatusCode, Value) {
        let r = self.router_send(request).await;
        let status = r.status();
        let bytes = to_bytes(r.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or_else(|_| String::from_utf8_lossy(&bytes).into()))
    }

    pub async fn mcp(&self, who: &str, version: &str, method: &str, params: Value) -> Value {
        self.mcp_at("/mcp/r", who, version, method, params).await
    }
    /// The same at an address that names areas.
    pub async fn mcp_at(&self, at: &str, who: &str, version: &str, method: &str, mut params: Value) -> Value {
        if version == NEW {
            params["_meta"] = json!({
                "io.modelcontextprotocol/protocolVersion": version,
                "io.modelcontextprotocol/clientCapabilities": {},
            });
        }
        let mut r = Request::post(at)
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", version)
            .header("mcp-method", method)
            .header("authorization", format!("Bearer {}", secret(who)));
        if let Some(name) = params["name"].as_str().or(params["uri"].as_str()) {
            r = r.header("mcp-name", name);
        }
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        self.send(r.body(Body::from(body.to_string())).unwrap()).await.1
    }

    /// Asks for one operation. A refusal is what the client was told.
    pub async fn ask(&self, way: Way, who: &str, op: &str, input: &Value, how: &How) -> Result<Value, Value> {
        match way {
            Way::Api | Way::Web => {
                let r = Request::post(format!("/api/v1/r/{op}")).header("content-type", "application/json");
                // An agent has no browser. Using a token is written down now and then. The same
                // happens here for a person, so that what follows has the same number in every log.
                let now = self.clock.load(Ordering::SeqCst);
                let in_browser =
                    way == Way::Web && who != "agent" && self.engine.sign_in("r", &secret(who), "web", now).is_ok();
                let mut r = if in_browser {
                    r.header("cookie", format!("account={}", session(who)))
                } else {
                    r.header("authorization", format!("Bearer {}", secret(who)))
                };
                if let Some(k) = &how.key {
                    r = r.header("idempotency-key", k);
                }
                if let Some((s, n)) = &how.expect {
                    r = r.header("expect-version", format!("{s}@{n}"));
                }
                if how.preview {
                    r = r.header("preview", "true");
                }
                let (status, body) = self.send(r.body(Body::from(input.to_string())).unwrap()).await;
                if status.is_success() { Ok(body["output"].clone()) } else { Err(body) }
            }
            Way::Mcp | Way::OlderMcp => {
                let mut arguments = input.clone();
                // A long answer is cut for an agent unless it asks for all of it.
                let mut request =
                    if self.engine.registry().ops[op].is_query() { json!({ "full": true }) } else { json!({}) };
                if let Some(k) = &how.key {
                    request["key"] = json!(k);
                }
                if let Some((s, n)) = &how.expect {
                    request["expect"] = json!({ "subject": s, "version": n });
                }
                if how.preview {
                    request["preview"] = json!(true);
                }
                if request != json!({}) {
                    arguments["_request"] = request;
                }
                let version = if way == Way::Mcp { NEW } else { OLD };
                let name = server::mcp::tool_name(op);
                let answer =
                    self.mcp(who, version, "tools/call", json!({ "name": name, "arguments": arguments })).await;
                // Without a valid token there is no answer from MCP, only from the server.
                if answer["code"] == "sign_in" {
                    return Err(answer);
                }
                let result = &answer["result"];
                assert!(result.is_object(), "{op}: {answer}");
                let text: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
                if result["isError"] == true {
                    Err(text)
                } else if how.preview {
                    Ok(text["would_answer"].clone())
                } else {
                    // The older version can give a list only as text.
                    let given = result.get("structuredContent").cloned();
                    assert_eq!(given.is_none(), way == Way::OlderMcp && !text.is_object(), "{op}");
                    Ok(given.unwrap_or(text))
                }
            }
        }
    }

    /// Over MCP an agent is told with whatever it does next how the questions ended that it asked, and they
    /// count as heard. The other ways leave it to the agent to ask, so here it does, and all ways go on alike.
    pub async fn hears(&self, way: Way, who: &str, done: &str) {
        let mcp = matches!(way, Way::Mcp | Way::OlderMcp);
        if mcp || ["decisions.answers", "decisions.heard"].contains(&done) {
            return;
        }
        // Refused to a token that may do less, as over MCP.
        let Ok(new) = self.ask(way, who, "decisions.answers", &json!({}), &How::default()).await else { return };
        let ids: Vec<&Value> = new["items"].as_array().into_iter().flatten().map(|x| &x["decision"]).collect();
        if !ids.is_empty() {
            let _ = self.ask(way, who, "decisions.heard", &json!({ "decisions": ids }), &How::default()).await;
        }
    }

    /// Everything that happened.
    pub fn log(&self) -> Vec<LogRecord> {
        let mut out = Vec::new();
        self.store
            .read("r", &mut |s| {
                out = s.log(0, usize::MAX)?;
                Ok(())
            })
            .unwrap();
        out
    }
    /// The same without what may differ between routes: the route, through which program or device,
    /// and the seals over it.
    pub fn history(&self) -> Vec<LogRecord> {
        let mut out = self.log();
        for r in &mut out {
            r.actor.route.clear();
            (r.actor.client, r.actor.device) = (None, None);
            for e in &mut r.events {
                e.data = whoever_carried_it(&e.data);
            }
            // Revoking a token revokes what was made with it, also for others, and a browser makes
            // nothing with one. So only the token that was asked about is compared.
            let mut revoked = 0;
            r.events.retain(|e| {
                revoked += u32::from(e.kind == "token.revoked");
                e.kind != "token.revoked" || revoked == 1
            });
            r.hash.clear();
            r.previous.clear();
        }
        out
    }
}
