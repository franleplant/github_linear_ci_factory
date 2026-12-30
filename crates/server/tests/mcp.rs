//! What MCP adds to the operations: following (MCP-11), answers that fit (MCP-7), resources, and
//! what the standard says about requests (MCP-14).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::{How, NEW, OLD, Side, Way, secret, session};
use serde_json::{Value, json};
use sim::inputs::{self, Seen};
use sim::rng::Rng;
use std::collections::BTreeSet;
use std::time::Duration;
use tokio_stream::StreamExt;

/// An open stream, read message by message.
struct Listening {
    body: axum::body::BodyDataStream,
    text: String,
}
impl Listening {
    async fn start(s: &Side, who: &str, uris: &[&str], after: Option<u64>) -> Self {
        let mut meta = json!({
            "io.modelcontextprotocol/protocolVersion": NEW, "io.modelcontextprotocol/clientCapabilities": {}
        });
        if let Some(n) = after {
            meta["io.plumbline/after"] = json!(n);
        }
        let params = json!({ "_meta": meta, "notifications": { "resourceSubscriptions": uris } });
        let message = json!({ "jsonrpc": "2.0", "id": "mine", "method": "subscriptions/listen", "params": params });
        let r = s.router_send(request(who, NEW, &message)).await;
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()["content-type"], "text/event-stream");
        Listening { body: r.into_body().into_data_stream(), text: String::new() }
    }
    /// The next message, or `None` if nothing comes for a while. `Err` when the stream has ended.
    async fn next(&mut self) -> Result<Option<Value>, ()> {
        loop {
            if let Some((event, rest)) = self.text.split_once("\n\n") {
                let data = event.lines().find_map(|l| l.strip_prefix("data: ")).map(str::to_owned);
                self.text = rest.to_owned();
                if let Some(d) = data {
                    return Ok(Some(serde_json::from_str(&d).unwrap()));
                }
                continue;
            }
            match tokio::time::timeout(Duration::from_millis(900), self.body.next()).await {
                Err(_) => return Ok(None),
                Ok(None) => return Err(()),
                Ok(Some(bytes)) => self.text.push_str(std::str::from_utf8(&bytes.unwrap()).unwrap()),
            }
        }
    }
    /// The addresses said to have changed until it is quiet, and the last position told.
    async fn quiet(&mut self) -> (BTreeSet<String>, u64) {
        let (mut uris, mut at) = (BTreeSet::new(), 0);
        while let Ok(Some(m)) = self.next().await {
            let meta = &m["params"]["_meta"];
            assert_eq!(meta["io.modelcontextprotocol/subscriptionId"], "mine");
            at = meta["io.plumbline/after"].as_u64().unwrap();
            if m["method"] == "notifications/resources/updated" {
                uris.insert(m["params"]["uri"].as_str().unwrap().to_owned());
            }
        }
        (uris, at)
    }
}

fn request(who: &str, version: &str, message: &Value) -> Request<Body> {
    let mut r = Request::post("/mcp/r")
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", version)
        .header("authorization", format!("Bearer {}", secret(who)));
    if version == NEW {
        r = r.header("mcp-method", message["method"].as_str().unwrap());
        if let Some(n) = message["params"]["name"].as_str().or(message["params"]["uri"].as_str()) {
            r = r.header("mcp-name", n);
        }
    }
    r.body(Body::from(message.to_string())).unwrap()
}

async fn ticket(s: &Side, title: &str) -> String {
    act(s, "tickets.create", json!({ "team": "core", "title": title })).await["id"].as_str().unwrap().to_owned()
}
async fn act(s: &Side, op: &str, input: Value) -> Value {
    s.ask(Way::Api, "owner", op, &input, &How::default()).await.unwrap()
}
async fn read(s: &Side, who: &str, uri: &str) -> Value {
    let answer = s.mcp(who, NEW, "resources/read", json!({ "uri": uri })).await;
    // Refused because of what is read, and not because of how it was asked for.
    assert!(answer["result"].is_object() || answer["error"]["data"]["code"].is_string(), "{uri}: {answer}");
    answer
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_is_told_what_changed_and_catches_up_after_a_break() {
    let s = Side::new().await;
    let (a, b) = (ticket(&s, "A").await, ticket(&s, "B").await);
    let (a_uri, b_uri) = (format!("plumbline://tickets/get?ticket={a}"), format!("plumbline://tickets/get?ticket={b}"));
    let ready = "plumbline://tickets/ready?team=core";
    let all = [a_uri.as_str(), b_uri.as_str(), ready, "plumbline://tickets/create?team=core"];

    let mut l = Listening::start(&s, "owner", &all, None).await;
    let first = l.next().await.unwrap().unwrap();
    assert_eq!(first["method"], "notifications/subscriptions/acknowledged");
    // What cannot be followed is left out.
    assert_eq!(first["params"]["notifications"]["resourceSubscriptions"], json!(all[..3]));
    assert_eq!(l.quiet().await.0, BTreeSet::new());

    let held = act(&s, "tickets.claim", json!({ "ticket": a })).await;
    let (changed, at) = l.quiet().await;
    assert_eq!(changed, BTreeSet::from([a_uri.clone(), ready.to_owned()]));
    // A change that shows in none of them is not told.
    act(&s, "access.create_team", json!({ "name": "Other", "handle": "other" })).await;
    let (changed, _) = l.quiet().await;
    assert_eq!(changed, BTreeSet::new());

    // The connection breaks, and things happen meanwhile.
    drop(l);
    act(&s, "tickets.finish", json!({ "ticket": a, "epoch": held["hold"]["epoch"] })).await;
    let mut l = Listening::start(&s, "owner", &all, Some(at)).await;
    let (changed, at) = l.quiet().await;
    assert!(changed.contains(&a_uri), "{changed:?}");
    drop(l);
    // Nothing happened during this one.
    let mut l = Listening::start(&s, "owner", &all, Some(at)).await;
    assert_eq!(l.quiet().await.0, BTreeSet::new());

    // The same can be asked for as a list, which says exactly what happened.
    let kinds: Vec<Value> =
        act(&s, "activity.list", json!({ "after": 0, "subject": format!("ticket:{a}") })).await["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["kind"].clone())
            .collect();
    assert_eq!(kinds, ["ticket.created", "ticket.moved", "ticket.claimed", "ticket.moved", "ticket.closed"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn following_ends_with_access() {
    let s = Side::new().await;
    act(&s, "access.create_team", json!({ "name": "Secret", "handle": "secret", "visibility": "private" })).await;
    let guest = act(&s, "access.members", json!({})).await["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "agent")
        .unwrap()["id"]
        .clone();
    let give = |level: &str| json!({ "place": "team:secret", "to": { "member": guest }, "level": level });
    act(&s, "access.give", give("read")).await;
    let uri = "plumbline://tickets/list?team=secret";
    let mut l = Listening::start(&s, "agent", &[uri], None).await;
    l.quiet().await;
    act(&s, "tickets.create", json!({ "team": "secret", "title": "One" })).await;
    assert_eq!(l.quiet().await.0.len(), 1);
    // They are told that it reads differently, and reading it says that it is not there.
    act(&s, "access.give", give("none")).await;
    assert_eq!(l.quiet().await.0.len(), 1);
    assert!(read(&s, "agent", uri).await["error"]["message"].is_string());
    act(&s, "tickets.create", json!({ "team": "secret", "title": "Two" })).await;
    assert_eq!(l.quiet().await.0.len(), 0, "they learned that something happened there");
    act(&s, "access.remove_member", json!({ "member": guest })).await;
    while let Ok(m) = l.next().await {
        assert!(m.is_none() || m.unwrap()["params"]["uri"] == uri);
    }
}

/// After any change, whoever follows a view is told if and only if it reads differently.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_that_changes_a_view_goes_untold() {
    let mut runs = Vec::new();
    for seed in 0..12 {
        runs.push(tokio::spawn(async move {
            let s = Side::new().await;
            let mut rng = Rng(seed);
            let mut seen = Seen::default();
            seen.add("team", "core");
            for t in ["A", "B", "C"] {
                seen.learn(&json!({ "ticket": ticket(&s, t).await }));
            }
            let ops: Vec<_> = s.engine.registry().ops.values().filter(|o| !o.is_query()).cloned().collect();
            let views: Vec<_> = s.engine.registry().ops.values().filter(|o| o.is_query()).cloned().collect();
            let mut uris: Vec<String> = Vec::new();
            for v in &views {
                let schema = Value::from(v.input.clone());
                let uri = server::mcp::resources::uri(v, &inputs::make(&mut rng, &seen, &schema, &schema, ""));
                uris.push(uri);
            }
            let named: Vec<&str> = uris.iter().map(String::as_str).collect();
            // One stream follows at most 100, and says which when it begins.
            let mut streams = Vec::new();
            for some in named.chunks(100) {
                let mut l = Listening::start(&s, "owner", some, None).await;
                l.quiet().await;
                streams.push(l);
            }
            let mut told = 0;
            let mut before = Vec::new();
            for u in &uris {
                before.push(read(&s, "owner", u).await);
            }
            for _ in 0..6 {
                for _ in 0..12 {
                    let op = &ops[rng.below(ops.len())];
                    // Signing the reader out ends the stream, which has its own test.
                    if op.name == "access.revoke_token" {
                        continue;
                    }
                    let schema = Value::from(op.input.clone());
                    let input = inputs::make(&mut rng, &seen, &schema, &schema, "");
                    if let Ok(v) = s.ask(Way::Api, "owner", op.name, &input, &How::default()).await {
                        seen.learn(&v);
                    }
                }
                let mut changed = BTreeSet::new();
                for l in &mut streams {
                    changed.extend(l.quiet().await.0);
                }
                told += changed.len();
                for (u, b) in uris.iter().zip(&mut before) {
                    let now = read(&s, "owner", u).await;
                    // Something can change and change back, so being told of more is allowed.
                    assert!(
                        now == *b || changed.contains(u),
                        "seed {seed}: {u} changed and nobody was told\n{b}\n{now}"
                    );
                    *b = now;
                }
            }
            told
        }));
    }
    let mut told = 0;
    for r in runs {
        told += r.await.unwrap();
    }
    println!("told of {told} changes");
    assert!(told > 100);
}

#[tokio::test]
async fn a_long_answer_is_cut_and_says_how_to_get_the_rest() {
    let s = Side::new().await;
    let text = (0..20_000).map(|n| format!("{n} ")).collect::<String>();
    let made = act(&s, "tickets.create", json!({ "team": "core", "title": "Long", "description": text })).await;
    let ask = async |request: Value| {
        let arguments = json!({ "ticket": made["id"], "_request": request });
        s.mcp("owner", NEW, "tools/call", json!({ "name": "tickets_get", "arguments": arguments })).await["result"]
            .clone()
    };
    let first = ask(json!({})).await;
    let said = first["content"][0]["text"].as_str().unwrap();
    assert!(said.len() < 26_000 && said.contains("_cut"), "{}", said.len());
    // Following what it says gives all of it.
    let (mut got, mut answer) = (String::new(), first);
    loop {
        let a = &answer["structuredContent"];
        got.push_str(a["description"].as_str().or(a["ticket"]["description"].as_str()).unwrap());
        let Some(how) = a["_cut"]["how"].as_str() else { break };
        let next = how.split_once("\"_request\": ").unwrap().1.split_once(" to go on").unwrap().0;
        answer = ask(serde_json::from_str(next).unwrap()).await;
    }
    assert_eq!(got, text);
    assert_eq!(ask(json!({ "full": true })).await["structuredContent"]["_cut"], Value::Null);
}

#[tokio::test]
async fn a_view_reads_the_same_as_a_resource_and_as_a_tool() {
    let s = Side::new().await;
    let t = ticket(&s, "T").await;
    let mut rng = Rng(3);
    let mut seen = Seen::default();
    seen.add("team", "core");
    seen.learn(&json!({ "ticket": t }));
    let (mut yes, mut no) = (0, 0);
    for op in s.engine.registry().ops.values().filter(|o| o.is_query()) {
        for _ in 0..40 {
            let schema = Value::from(op.input.clone());
            let input = inputs::make(&mut rng, &seen, &schema, &schema, "");
            let answer = read(&s, "owner", &server::mcp::resources::uri(op, &input)).await;
            match s.ask(Way::Mcp, "owner", op.name, &input, &How::default()).await {
                Ok(v) => {
                    let text = answer["result"]["contents"][0]["text"].as_str();
                    let text = text.unwrap_or_else(|| panic!("{} {input}: {answer}", op.name));
                    assert_eq!(serde_json::from_str::<Value>(text).unwrap(), v, "{} {input}", op.name);
                    yes += 1;
                }
                Err(e) => {
                    assert_eq!(answer["error"]["message"], e["message"], "{} {input}", op.name);
                    no += 1;
                }
            }
        }
    }
    println!("{yes} read, {no} refused");
    assert!(yes > 200 && no > 20);
}

#[tokio::test]
async fn requests_that_break_the_standard_are_refused_as_it_says() {
    let s = Side::new().await;
    let meta =
        json!({ "io.modelcontextprotocol/protocolVersion": NEW, "io.modelcontextprotocol/clientCapabilities": {} });
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": { "_meta": meta } });
    let send = async |r: Request<Body>| {
        let (status, body) = s.send(r).await;
        (status.as_u16(), body["error"]["code"].as_i64().unwrap_or(0))
    };
    assert_eq!(send(request("owner", NEW, &list)).await, (200, 0));

    // A header that says something else than the message.
    let mut r = request("owner", NEW, &list);
    r.headers_mut().insert("mcp-method", "tools/call".parse().unwrap());
    assert_eq!(send(r).await, (400, -32020));
    let mut r = request("owner", NEW, &list);
    r.headers_mut().remove("mcp-method");
    assert_eq!(send(r).await, (400, -32020));
    assert_eq!(send(request("owner", OLD, &list)).await, (400, -32020));
    // A version from the future.
    let mut r = request("owner", NEW, &list);
    r.headers_mut().insert("mcp-protocol-version", "2031-01-01".parse().unwrap());
    assert_eq!(send(r).await, (400, -32022));
    // A method nobody has.
    let unknown = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/juggle", "params": { "_meta": meta } });
    assert_eq!(send(request("owner", NEW, &unknown)).await, (404, -32601));

    // A page from elsewhere, and a browser's own sign-in, which another page could use.
    let mut r = request("owner", NEW, &list);
    r.headers_mut().insert("origin", "https://elsewhere.example".parse().unwrap());
    assert_eq!(send(r).await.0, 403);
    let mut r = request("owner", NEW, &list);
    r.headers_mut().insert("origin", "http://localhost:6274".parse().unwrap());
    assert_eq!(send(r).await.0, 200);
    let mut r = request("owner", NEW, &list);
    r.headers_mut().remove("authorization");
    r.headers_mut().insert("cookie", format!("account={}", session("owner")).parse().unwrap());
    let answer = s.router_send(r).await;
    assert_eq!(answer.status(), 401);
    assert!(answer.headers().contains_key("www-authenticate"));
    // The older version could open a stream or end a session here. There are none.
    for method in ["GET", "DELETE"] {
        let r = Request::builder().method(method).uri("/mcp/r").body(Body::empty()).unwrap();
        assert_eq!(s.router_send(r).await.status(), 405);
    }
    // A notification has no answer.
    let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let r = s.router_send(request("owner", OLD, &note)).await;
    assert_eq!(r.status(), 202);

    // Only some areas, for a client that cannot hold every tool.
    let mut r = request("owner", NEW, &list);
    *r.uri_mut() = "/mcp/r?areas=tickets,docs".parse().unwrap();
    let tools = s.send(r).await.1["result"]["tools"].as_array().unwrap().clone();
    assert!(!tools.is_empty() && tools.iter().all(|t| t["name"].as_str().unwrap().starts_with(['t', 'd'])));
    let mut r = request("owner", NEW, &list);
    *r.uri_mut() = "/mcp/r?areas=tikets".parse().unwrap();
    assert_eq!(send(r).await.1, -32602);
}

/// MCP-7: whoever connects without naming areas gets what a model can hold: the tools of everyday work,
/// one that finds any other, and one that calls it with the same rules.
#[tokio::test]
async fn a_client_begins_with_the_tools_of_everyday_work_and_finds_the_rest() {
    let s = Side::new().await;
    for version in [NEW, OLD] {
        let all = s.mcp("agent", version, "tools/list", json!({})).await;
        let tools = all["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 45, "every one that is named is there");
        assert!(all.to_string().len() < 100_000, "{} characters", all.to_string().len());
        for t in tools {
            assert_eq!(t["inputSchema"]["type"], "object", "{t}");
            assert!(t["outputSchema"].is_null(), "{t}");
        }
        let call = async |name: &str, arguments: Value| {
            let done = s.mcp("owner", version, "tools/call", json!({ "name": name, "arguments": arguments })).await;
            if done["error"].is_null() { done["result"].clone() } else { done }
        };
        let find = async |words: &str| {
            let found = call("find_tools", json!({ "words": words })).await["structuredContent"].clone();
            let names = |of: &str| {
                let all = found[of].as_array().unwrap().iter();
                all.map(|t| t["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
            };
            (names("tools"), names("more"), found)
        };
        for (words, name) in [
            ("revert a merged change", "pulls_revert"),
            ("cancel a ticket", "tickets_cancel"),
            ("create a repository", "code_create"),
            ("who has access to a place", "access_place"),
            ("start a workflow", "workflows_start"),
        ] {
            let (best, _, found) = find(words).await;
            assert!(best.iter().any(|n| n == name), "{words}: {best:?}");
            assert!(found["tools"][0]["inputSchema"]["properties"].is_object());
        }
        assert_eq!(find("tickets.cancel").await.0, ["tickets_cancel"]);
        let (none, whole, _) = find("workflows").await;
        assert!(none.is_empty() && whole.len() > 5 && whole.iter().all(|n| n.starts_with("workflows_")));
        assert!(find("xyzzy").await.2["next"].as_str().unwrap().contains("tickets"));

        // What was found is used as if it had been listed, and refused as if it had been.
        let t = ticket(&s, "Called off").await;
        let wrong = call("use_tool", json!({ "name": "tickets_cancel", "arguments": { "tickt": t } })).await;
        assert!(wrong["isError"] == true && wrong.to_string().contains("takes no field called tickt"), "{wrong}");
        let input = json!({ "ticket": t, "reason": "Nobody wants it" });
        // Written as text, as some models do.
        let done = call("use_tool", json!({ "name": "tickets_cancel", "arguments": input.to_string() })).await;
        assert_eq!(done["isError"], false, "{done}");
        // A name that is nearly right leads to the right one.
        let near = call("tickets_take", json!({})).await["error"]["message"].as_str().unwrap().to_owned();
        assert!(near.contains("find_tools"), "{near}");
    }
}

/// FAC-4: an agent that runs elsewhere joins through MCP. It takes a ticket, proposes a change and
/// hands in evidence as the member it is, with whoever answers for it, and nothing it did passes
/// for work that Plumbline ran.
#[tokio::test]
async fn an_agent_that_runs_elsewhere_works_as_a_member_with_a_sponsor() {
    let s = Side::new().await;
    let outside = async |op: &str, input: Value| {
        let done = s.ask(Way::Mcp, "agent", op, &input, &How::default()).await;
        done.unwrap_or_else(|e| panic!("{op}: {e}"))
    };
    let me = outside("access.me", json!({})).await["id"].clone();
    let t = ticket(&s, "Tea pays for the cups").await;
    let shop = act(&s, "code.create", json!({ "name": "shop" })).await["id"].as_str().unwrap().to_owned();
    let change = |how: &str, text: &str| json!([{ "do": how, "path": "prices.toml", "text": text }]);
    let first = json!({ "repo": shop, "message": "Begin", "changes": change("add", "tea = 9\n") });
    let base = act(&s, "code.edit", first).await["commit"].clone();
    // It can do nothing here before someone lets it.
    let claim = json!({ "ticket": t });
    s.ask(Way::Mcp, "agent", "tickets.claim", &claim, &How::default()).await.unwrap_err();
    for place in ["team:core".to_owned(), format!("repo:{shop}")] {
        act(&s, "access.give", json!({ "place": place, "to": { "member": me }, "level": "write" })).await;
    }

    outside("tickets.claim", claim.clone()).await;
    s.ask(Way::Mcp, "owner", "tickets.claim", &claim, &How::default()).await.expect_err("it is taken");
    let edit = json!({
        "repo": shop, "from": base, "new_branch": "tea", "message": "Tea", "changes": change("write", "tea = 11\n"),
    });
    let commit = outside("code.edit", edit).await["commit"].clone();
    let pull = json!({ "repo": shop, "branch": "tea", "title": "Tea", "description": "As asked.", "closes": [t], "unsure": {} });
    let pull = outside("pulls.create", pull).await["pull"].clone();
    let report = r#"<testsuite name="prices"><testcase name="tea costs 11"/></testsuite>"#;
    let file = json!({ "name": "tests.xml", "base64": base64(report) });
    let file = outside("files.put", file).await["id"].clone();
    let hand_in = json!({ "repo": shop, "commit": commit, "format": "junit", "files": [file] });
    let batch = outside("evidence.submit", hand_in).await;

    // Everything is by the agent, and comes from no run of Plumbline.
    let held = act(&s, "tickets.get", claim).await["ticket"]["hold"]["holder"].clone();
    assert_eq!(held, me);
    for by in [&pull["author"], &batch["by"]] {
        assert_eq!((&by["member"], &by["run"]), (&me, &Value::Null), "{by}");
    }
    // The page says of evidence like this that it was reported, and not that it was run here.
    assert!(batch["source"]["reported"].is_object(), "{batch}");
    let who = act(&s, "access.who", json!({ "member": me })).await;
    assert_eq!((&who["kind"], &who["sponsor"]), (&json!("agent"), &json!("Owner")), "{who}");
}
fn base64(text: &str) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(text)
}

/// What a person said for all agents of a team comes with the next thing that an agent of it does,
/// whatever that is, and then only with the tickets it takes.
#[tokio::test(flavor = "multi_thread")]
async fn agents_at_work_hear_a_correction_with_the_next_thing_they_do() {
    let s = Side::new().await;
    let members = act(&s, "access.members", json!({})).await;
    let id =
        |name: &str| members["items"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap()["id"].clone();
    act(&s, "access.add_to_team", json!({ "team": "core", "member": id("agent") })).await;
    let uses = async |who: &str, version: &str, tool: &str, input: Value| {
        let params = json!({ "name": tool, "arguments": input });
        s.mcp(who, version, "tools/call", params).await["result"].clone()
    };
    let direct = uses("agent", OLD, "chat_open_direct", json!({ "members": [id("Owner")] })).await;
    let direct = format!("channel:{}", direct["structuredContent"]["id"].as_str().unwrap());
    let said = uses("agent", OLD, "chat_post", json!({ "conversation": direct, "text": "Done." })).await;
    let about = format!("message:{}", said["structuredContent"]["message"]["id"].as_str().unwrap());
    let text = "Name the test that shows it.";
    // Only a person at a screen agrees to one.
    let owner = id("Owner").as_str().unwrap().to_owned();
    let decides = |op: &str, input: Value, now: u64| {
        let actor = kernel::Actor { in_person: true, ..kernel::Actor::member(&owner, "web") };
        let request = kernel::Request { actor, op: op.into(), input, key: None, expect: None, preview: false };
        s.engine.run("r", request, now).unwrap().output
    };
    let c = decides("corrections.propose", json!({ "about": about, "text": text }), 2000);
    let keep = json!({ "correction": c["id"], "at": "team", "team": "core", "text": text });
    decides("corrections.keep", keep, 2000);
    let t = ticket(&s, "Count the coins").await;

    let look = json!({ "ticket": t });
    assert!(uses("owner", OLD, "tickets_get", look.clone()).await["structuredContent"]["_from_a_person"].is_null());
    let first = uses("agent", OLD, "tickets_get", look.clone()).await;
    assert_eq!(first["structuredContent"]["_from_a_person"]["from_now_on"], json!([text]));
    // Some clients show only the text.
    assert!(first["content"][0]["text"].as_str().unwrap().contains(text), "{first}");
    assert!(uses("agent", NEW, "tickets_get", look.clone()).await["structuredContent"]["_from_a_person"].is_null());
    let which = json!({ "correction": c["id"] });
    let reach = act(&s, "corrections.get", which).await["reach"].clone();
    assert!(reach["told"].as_array().unwrap().contains(&id("agent")), "{reach}");
    // It may be another program by now, which does not remember.
    let taken = uses("agent", OLD, "tickets_claim", look.clone()).await;
    assert_eq!(taken["structuredContent"]["_from_a_person"]["from_now_on"], json!([text]));

    decides("corrections.retire", json!({ "correction": c["id"], "why": "The page asks for it now." }), 3000);
    let last = uses("agent", OLD, "tickets_get", look.clone()).await;
    assert_eq!(last["structuredContent"]["_from_a_person"]["no_longer"], json!([text]));
    assert!(uses("agent", OLD, "tickets_get", look).await["structuredContent"]["_from_a_person"].is_null());

    // A question it asked was answered. It is told with whatever it does next, once.
    let options = json!([{ "label": "By hand" }, { "label": "With a machine" }]);
    let input = json!({ "conversation": format!("ticket:{t}"), "question": "How?", "options": options });
    let asked = uses("agent", OLD, "decisions_ask", input).await["structuredContent"]["id"].clone();
    decides("decisions.answer", json!({ "decision": asked, "option": 1 }), 2000);
    let told = uses("agent", OLD, "access_me", json!({})).await["structuredContent"]["_answers"].clone();
    assert_eq!((&told["items"][0]["decision"], &told["items"][0]["answer"]), (&asked, &json!("With a machine")));
    assert!(uses("agent", OLD, "access_me", json!({})).await["structuredContent"]["_answers"].is_null());
    assert!(act(&s, "decisions.get", json!({ "decision": asked })).await["decision"]["heard_at"].is_u64());
}

/// FAC-8: a message from a person and a ticket reach an agent that runs elsewhere with whatever it does next,
/// without the words, and a refusal says how to ask for what it lacks.
#[tokio::test]
async fn an_agent_elsewhere_hears_what_came_for_it_and_how_to_ask_for_access() {
    let s = Side::new().await;
    let uses = async |tool: &str, input: Value| {
        s.mcp("agent", OLD, "tools/call", json!({ "name": tool, "arguments": input })).await["result"].clone()
    };
    let settle = || {
        let now = s.clock.load(std::sync::atomic::Ordering::SeqCst);
        while s.engine.registry().workers.values().any(|work| work(&s.engine, "r", now).unwrap()) {}
    };
    let agent = uses("access_me", json!({})).await["structuredContent"]["id"].clone();
    settle();
    uses("access_me", json!({})).await;
    assert!(uses("access_me", json!({})).await["structuredContent"]["_new_for_you"].is_null());

    let direct = act(&s, "chat.open_direct", json!({ "members": [agent] })).await;
    let direct = format!("channel:{}", direct["id"].as_str().unwrap());
    act(&s, "chat.post", json!({ "conversation": direct, "text": "Leave out the bread." })).await;
    settle();
    let told = uses("access_me", json!({})).await;
    let new = &told["structuredContent"]["_new_for_you"];
    assert_eq!(new["items"][0]["what"], "Someone wrote to you.", "{told}");
    assert!(new["items"][0]["name"].is_string() && !told.to_string().contains("bread"), "{told}");
    assert!(uses("access_me", json!({})).await["structuredContent"]["_new_for_you"].is_null());

    act(&s, "access.create_team", json!({ "name": "Office", "handle": "off" })).await;
    let refused = uses("documents_create", json!({ "team": "off", "title": "Refund", "text": "3.20" })).await;
    let said: Value = serde_json::from_str(refused["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!((&refused["isError"], &said["_next"]["op"]), (&json!(true), &json!("agents.ask_access")), "{said}");
    let mut ask = said["_next"]["input"].clone();
    ask["why"] = json!("To write down a refund.");
    let asked = uses("agents_ask_access", ask).await;
    assert_eq!(asked["structuredContent"]["state"], "waiting", "{asked}");
}

/// PLAN-16: it would go on with what nobody wants any more, and find out only at the end.
#[tokio::test]
async fn an_agent_at_work_hears_that_its_goal_was_stopped_with_the_next_thing_it_does() {
    let s = Side::new().await;
    let me = act(&s, "access.me", json!({})).await["id"].as_str().unwrap().to_owned();
    let decides = |op: &str, input: Value| {
        let actor = kernel::Actor { in_person: true, ..kernel::Actor::member(&me, "web") };
        let r = kernel::Request { actor, op: op.into(), input, key: None, expect: None, preview: false };
        s.engine.run("r", r, s.clock.load(std::sync::atomic::Ordering::SeqCst)).unwrap().output
    };
    let project = decides("projects.create", json!({ "name": "Cards", "teams": ["core"], "state": "active" }));
    let new = json!({ "team": "core", "title": "Points", "project": project["id"], "unrelated": true });
    let t = decides("tickets.create", new)["id"].clone();
    let uses = async |tool: &str, input: Value| {
        s.mcp("agent", OLD, "tools/call", json!({ "name": tool, "arguments": input })).await["result"].clone()
    };
    let agent = uses("access_me", json!({})).await["structuredContent"]["id"].clone();
    decides("access.give", json!({ "place": "team:core", "to": { "member": agent }, "level": "write" }));
    let taken = uses("tickets_claim", json!({ "ticket": t })).await;
    assert_eq!(taken["isError"], false, "{taken}");
    let shown = decides("directions.propose", json!({ "project": project["id"], "kind": "stop", "why": "Tax first." }));
    decides("directions.agree", json!({ "direction": shown["direction"]["id"], "seen": shown["seen"] }));
    // Also when it is refused, because that may be why.
    let first = uses("tickets_finish", json!({ "ticket": t, "epoch": 1 })).await;
    assert_eq!(first["isError"], true, "{first}");
    let answer: Value = serde_json::from_str(first["content"][0]["text"].as_str().unwrap()).unwrap();
    let said = answer["_from_a_person"]["changed"][0].as_str().unwrap();
    assert!(said.contains("Why: Tax first.") && said.contains("Stop here."), "{said}");
    assert!(uses("access_me", json!({})).await["structuredContent"]["_from_a_person"].is_null());
    let after = decides("directions.get", json!({ "direction": shown["direction"]["id"] }));
    assert!(after["tickets"][0]["done"]["heard_at"].is_u64(), "{after}");
}
