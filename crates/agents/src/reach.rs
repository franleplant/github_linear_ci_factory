//! Carries out what agents ask connected services for (FAC-19). What it may do is decided just before,
//! with the access it has then: its tools, what is allowed on the connection, what its workflow lists
//! for a run that read something from outside (FAC-14), and whether what the run read may leave
//! (FAC-27). The key is only in the request, never in what the agent sees.

use crate::connections::{self, Connection, File, LOOK, Spec, Tool, Used};
use crate::flags;
use crate::keys::{self, How, Went};
use crate::mcp::{self, Server, Trouble};
use crate::stopped::{self, Cause};
use crate::work::{self, REACH, Wish};
use base64::Engine as _;
use kernel::{Actor, Engine, Fault, Level, Tx, View};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use workflows::outside::{self, Ask, Outside, Unanswered};
use workflows::{expr, model::Run};

const HOLD: u64 = outside::PATIENCE * 4;
const WHY: &str = "what an agent may do outside was decided from its own access";

/// Sends email. The server implements it with the mail service that it has.
pub trait Mailer: Send + Sync {
    /// `id` is the same each time the same letter is sent.
    fn send(&self, id: &str, to: &str, subject: &str, text: &str) -> Result<(), String>;
}
#[derive(Clone)]
pub struct Mail(pub Arc<dyn Mailer>);

/// Everything that a request needs, taken out before it is made.
struct Ready {
    c: Connection,
    f: File,
    tool: Tool,
    key: Option<String>,
    before: Option<String>,
    mark: Option<String>,
    input: Value,
}

pub fn reach(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = engine.take_effect(realm, REACH, "server", HOLD, now)? else { return Ok(false) };
    let w: Wish = serde_json::from_value(wish.payload.clone())?;
    let again = wish.attempts > 1;
    let (before, after) = (w.clone(), w.clone());
    let begun = engine.system(realm, "agents.reach", now, move |tx| begin(tx, &before, again))?.output;
    let said = match begun {
        // It was stopped meanwhile.
        Value::Null => None,
        Value::String(why) => Some((why, true, None)),
        Value::Bool(false) => Some((crate::compare::NOT_SENT.into(), false, None)),
        _ => {
            let look = |v: &View| v.as_system(WHY, |v| ready(v, &w));
            match engine.look(realm, Actor::nobody("system"), now, look)?.0 {
                None => None,
                Some(r) => {
                    let mut r = r;
                    let first = go(engine, realm, &r, &wish.id, now)?;
                    let all = [r.key.clone(), r.before.clone()];
                    let ((mut text, failed, trouble), went) = match r.before.take() {
                        None => (first, None),
                        Some(before) => keys::either(first, how, || {
                            r.key = Some(before);
                            go(engine, realm, &r, &wish.id, now)
                        })?,
                    };
                    for k in all.iter().flatten().filter(|k| k.len() >= 8) {
                        text = text.replace(k, "[key]");
                    }
                    Some((text, failed, Some((r.c.id, trouble, r.mark, went))))
                }
            }
        }
    };
    if let Some((text, failed, of)) = said {
        engine.system(realm, "agents.reached", now, move |tx| {
            if let Some((id, trouble, mark, went)) = of {
                if let Some(went) = went {
                    connections::key_went(tx, &id, mark.as_deref(), went)?;
                }
                connections::went(tx, &id, trouble.as_ref().map(|t| t.why.as_str()))?;
                match trouble {
                    None => stopped::ends(tx, &id)?,
                    Some(Wrong { waits: Some(cause), .. }) if stopped::begins(tx, &after, &id, cause)? => {
                        return Ok(Value::Null);
                    }
                    Some(_) => {}
                }
                // What an outside service says is not to be relied on (ACC-14), and is only for those
                // who can use the connection.
                tx.mark_untrusted(&after.at.0);
                tx.has_read(&after.at.0, &connections::place(&id))?;
            }
            work::did(tx, &after, &text, failed).map(|()| Value::Null)
        })?;
    }
    engine.finish_effect(realm, &wish, Value::Null, now)?;
    Ok(true)
}

/// `Null` if it no longer counts, `true` if it can go ahead, `false` if it is
/// only rehearsed, or in words why not.
fn begin(tx: &mut Tx, w: &Wish, again: bool) -> Result<Value, Fault> {
    let Some((s, what)) = work::undone(tx, w)? else { return Ok(Value::Null) };
    let Some(me) = work::actor(tx, &s)? else { return Ok(Value::Null) };
    let name = what.input["operation"].as_str().unwrap_or_default().to_owned();
    let no = |why: &str| Ok(Value::String(why.into()));
    let refused = |r: Result<(), Fault>| match r {
        Ok(()) => Ok(None),
        Err(Fault::Refused(r)) => Ok(Some(Value::String(r.message))),
        Err(other) => Err(other),
    };
    let found = of(tx, &name)?;
    // Whether there is one is told only to those who may use it.
    let Some((c, tool)) =
        found.filter(|(c, _)| tx.level_for(&me, &connections::place(&c.id)).is_ok_and(|l| l >= Level::Read))
    else {
        return no(
            "There is no such tool that you may use. Its workflow has to name the connection under may, read, such as connection:sentry.",
        );
    };
    if !tool.allowed {
        flags::refused(tx, &s, &name)?;
        return no("Whoever manages this connection has not allowed this tool.");
    }
    if let Some(why) = refused(tx.may_do(&me, &name))? {
        flags::refused(tx, &s, &name)?;
        return Ok(why);
    }
    if let Some(why) = refused(tx.may_send(&me, &connections::place(&c.id), c.inside))? {
        flags::refused(tx, &s, &name)?;
        return Ok(why);
    }
    if s.rehearses && tool.changes {
        return Ok(false.into());
    }
    if tool.changes && flags::holds_back(tx, &s.run)? {
        return no(
            "Something about this work was flagged, so nothing goes outside until a person has looked. Say in your report what you would have done.",
        );
    }
    if again && tool.changes {
        return no(
            "The server that did this stopped, and nobody knows whether it happened. Look whether it did before you try it again.",
        );
    }
    if !again {
        let used = Used { connection: c.id.clone(), tool: tool.name, run: s.run.clone(), member: s.agent.clone() };
        tx.emit(&connections::place(&c.id), &connections::place(&c.id).0, &used)?;
        tx.put(&Connection { used_at: Some(tx.now()), ..c })?;
    }
    Ok(true.into())
}
/// The connection and tool with a name such as `@sentry.get_issue`.
fn of(v: &View, name: &str) -> Result<Option<(Connection, Tool)>, Fault> {
    let Some((id, tool)) = name.strip_prefix('@').and_then(|n| n.split_once('.')) else { return Ok(None) };
    let Some(c) = v.get::<Connection>(&id.to_owned())? else { return Ok(None) };
    let tool = c.tools.iter().find(|t| t.name == tool).cloned();
    Ok(tool.map(|t| (c, t)))
}
fn ready(v: &View, w: &Wish) -> Result<Option<Ready>, Fault> {
    let Some((_, what)) = work::undone(v, w)? else { return Ok(None) };
    let Some((c, tool)) = of(v, what.input["operation"].as_str().unwrap_or_default())? else { return Ok(None) };
    let input = match &what.input["input"] {
        // Some models write the input as text.
        Value::String(t) => serde_json::from_str(t).unwrap_or(Value::Null),
        v => v.clone(),
    };
    let connections::Open { key, before, mark } = connections::open_keys(v, &c)?;
    Ok(Some(Ready { f: connections::service(&c.service)?, key, before, mark, tool, input, c }))
}

/// What people have to put right.
struct Wrong {
    why: String,
    /// The service did nothing, so the agent can wait until it does.
    waits: Option<Cause>,
    /// The service knows the key, which may not do this.
    lacks: bool,
}
fn wrong(why: impl Into<String>, waits: Option<Cause>) -> Option<Wrong> {
    Some(Wrong { why: why.into(), waits, lacks: false })
}
/// What an answer says about the key.
fn how((_, failed, wrong): &Told) -> How {
    match wrong {
        Some(Wrong { waits: Some(Cause::Key), .. }) => How::Refused,
        Some(Wrong { lacks: true, .. }) => How::Lacks,
        _ if *failed => How::Unsure,
        _ => How::In,
    }
}
/// What the agent is told, whether that is a failure, and what is wrong with the service, if anything.
type Told = (String, bool, Option<Wrong>);
/// What a service says of a key instead of answering 401.
const LOCKED_OUT: [&str; 5] = ["invalid_auth", "not_authed", "token_expired", "token_revoked", "account_inactive"];

fn is_locked_out(status: u16, fails: Option<&Value>) -> bool {
    status == 401 || fails.and_then(Value::as_str).is_some_and(|f| LOCKED_OUT.contains(&f))
}

fn go(engine: &Engine, realm: &str, r: &Ready, id: &str, now: u64) -> Result<Told, Fault> {
    let look = |v: &View| v.service::<Outside>().cloned();
    if r.f.mail {
        let post = engine.look(realm, Actor::nobody("system"), now, |v| v.service::<Mail>().cloned())?.0;
        return Ok(letter(&*post.0, id, &r.input));
    }
    let net = engine.look(realm, Actor::nobody("system"), now, look)?.0;
    Ok(if r.f.speaks_mcp { call_mcp(&*net.0, r) } else { call(&*net.0, r) })
}
fn letter(post: &dyn Mailer, id: &str, input: &Value) -> Told {
    let text = |name: &str| input[name].as_str().unwrap_or_default().trim().to_owned();
    let (to, subject) = (text("to"), text("subject"));
    let one = to.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.'))
        && !to.contains([',', ';', ' ', '\n', '<']);
    if !one || subject.is_empty() || subject.contains('\n') {
        return ("Give one email address in to, a subject of one line, and a text.".into(), true, None);
    }
    match post.send(id, &to, &subject, &text("text")) {
        Ok(()) => ("Sent.".into(), false, None),
        Err(why) => (format!("It could not be sent: {why}"), true, wrong(why, None)),
    }
}

/// What lets us in, and what the service always wants.
fn headers(f: &File, key: Option<&str>) -> BTreeMap<String, String> {
    let mut out = f.headers.clone();
    if let (Some((name, value)), Some(key)) = (&f.auth, key) {
        let encoded = base64::engine::general_purpose::STANDARD.encode(key);
        out.insert(name.clone(), value.replace("{base64}", &encoded).replace("{key}", key));
    }
    out
}
fn request(f: &File, t: &Spec, address: &str, key: Option<&str>, input: &Value) -> Result<Ask, String> {
    let given = |n: &&String| !matches!(&input[n.as_str()], Value::Null) || t.optional.contains(*n);
    if let Some(missing) = t.input.keys().find(|n| !given(n)) {
        return Err(format!("Give {missing}: {}", t.input[missing]));
    }
    // Only what the tool takes, and as text, as it says.
    let words = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    };
    let about: Value = t.input.keys().map(|n| (n.clone(), Value::String(words(&input[n.as_str()])))).collect();
    let mut all = headers(f, key);
    for (name, value) in &t.headers {
        let v = expr::fill(&json!(value), &about)?;
        // A line break would begin a header that nobody meant.
        all.insert(name.clone(), words(&v).replace(['\r', '\n'], " "));
    }
    let body = match &t.body {
        None => None,
        Some(b) => {
            let mut b = expr::fill(b, &about)?;
            if let Value::Object(o) = &mut b {
                o.retain(|name, v| !(t.optional.contains(name) && *v == ""));
            }
            all.insert("content-type".into(), "application/json".into());
            Some(b.to_string())
        }
    };
    let url = outside::address(&format!("{address}{}", t.path), &about)?;
    Ok(Ask { method: t.method.clone().unwrap_or_else(|| "GET".into()), url, headers: all, body })
}
fn call(net: &dyn outside::Network, r: &Ready) -> Told {
    let Some(t) = r.f.tools.iter().find(|t| t.name == r.tool.name) else {
        return ("This tool is no longer there.".into(), true, None);
    };
    let address = r.c.address.as_deref().unwrap_or_default();
    let ask = match request(&r.f, t, address, r.key.as_deref(), &r.input) {
        Ok(a) => a,
        Err(why) => return (why, true, None),
    };
    let a = match net.call(&ask) {
        Ok(a) => a,
        Err(Unanswered { may_have_arrived: true, why }) if t.changes => {
            return (
                format!("{why} Nobody knows whether it happened. Look before you try it again."),
                true,
                wrong(why, None),
            );
        }
        Err(u) => return (u.why.clone(), true, wrong(u.why, Some(Cause::Silent))),
    };
    let said: Option<Value> = serde_json::from_str(&a.body).ok();
    let fails = r.f.fails.as_ref().and_then(|f| said.as_ref()?.get(f)).filter(|v| !v.is_null());
    let failed = fails.is_some();
    let locked_out = is_locked_out(a.status, fails);
    if !(200..300).contains(&a.status) || failed {
        let said = |why: &str| format!("It answered {}. {why}", a.status);
        let trouble = match a.status {
            _ if locked_out => wrong("It does not accept the key. That may have run out.", Some(Cause::Key)),
            403 => Some(Wrong { why: said("Its key may be wrong or lack a right."), waits: None, lacks: true }),
            429 | 503 => wrong(said("It can do nothing now."), Some(Cause::Silent)),
            502 | 504 if !t.changes => wrong(said("It can do nothing now."), Some(Cause::Silent)),
            _ => None,
        };
        return (format!("The service answered {}: {}", a.status, expr::cut(&a.body, 2_000)), true, trouble);
    }
    let text = match said {
        Some(mut v) => {
            if !t.keep.is_empty() {
                only(&mut v, &t.keep);
            }
            v.to_string()
        }
        None if a.body.trim().is_empty() => "Done.".into(),
        None => a.body,
    };
    (text, false, None)
}
/// Leaves only the named parts, at any depth. Most answers are mostly addresses of other things.
fn only(v: &mut Value, keep: &[String]) {
    match v {
        Value::Object(o) => {
            o.retain(|name, v| !v.is_null() && keep.contains(name));
            o.values_mut().for_each(|v| only(v, keep));
        }
        Value::Array(a) => a.iter_mut().for_each(|v| only(v, keep)),
        _ => {}
    }
}

fn call_mcp(net: &dyn outside::Network, r: &Ready) -> Told {
    let headers = headers(&r.f, r.key.as_deref());
    let server = Server { net, url: r.c.address.as_deref().unwrap_or_default(), headers: &headers };
    let extra = mcp::headers(&r.tool.input, &r.input).unwrap_or_default();
    let input = if r.input.is_object() { r.input.clone() } else { json!({}) };
    match server.ask("tools/call", json!({ "name": r.tool.name, "arguments": input }), &extra) {
        Ok(v) => {
            let parts = v["content"].as_array().into_iter().flatten();
            let text = |p: &Value| match p["type"].as_str() {
                Some("text") => p["text"].as_str().map(Into::into),
                Some("resource") => p["resource"]["text"].as_str().map(Into::into),
                Some("resource_link") => p["uri"].as_str().map(Into::into),
                Some(other) => Some(format!("[{other}, which cannot be shown here]")),
                None => None,
            };
            let mut all: Vec<String> = parts.filter_map(text).collect();
            if all.is_empty() && !v["structuredContent"].is_null() {
                all.push(v["structuredContent"].to_string());
            }
            if v["resultType"] == "input_required" || v.get("inputRequests").is_some() {
                return (
                    "It asks for something that only a person at its own screen could give, so it did nothing.".into(),
                    true,
                    None,
                );
            }
            let text = if all.is_empty() { "Done.".into() } else { all.join("\n") };
            (text, v["isError"] == true, None)
        }
        Err(Trouble::Said(why)) => (why, true, None),
        Err(Trouble::Refused(why)) => (why.clone(), true, wrong(why, None)),
        Err(Trouble::LockedOut) => {
            let why = "It does not accept the key. That may have run out.";
            (why.into(), true, wrong(why, Some(Cause::Key)))
        }
        Err(Trouble::Away(why)) => (why.clone(), true, wrong(why, Some(Cause::Silent))),
        Err(Trouble::Unknown(why)) if !r.tool.changes => (why.clone(), true, wrong(why, Some(Cause::Silent))),
        Err(Trouble::Unknown(why)) => {
            (format!("{why} Nobody knows whether it happened. Look before you try it again."), true, wrong(why, None))
        }
    }
}

/// Asks a service whether it accepts a key, and when that ends.
fn check(net: &dyn outside::Network, f: &File, path: &str, c: &Connection, key: Option<&str>) -> (How, Option<u64>) {
    let url = format!("{}{path}", c.address.as_deref().unwrap_or_default());
    let ask = Ask { method: "GET".into(), url, headers: headers(f, key), body: None };
    let Ok(a) = net.call(&ask) else { return (How::Unsure, None) };
    let said: Value = serde_json::from_str(&a.body).unwrap_or_default();
    let fails = f.fails.as_ref().and_then(|f| said.get(f)).filter(|v| !v.is_null());
    if is_locked_out(a.status, fails) {
        return (How::Refused, None);
    }
    // Anything else can have another reason, such as a key that may do only what agents need.
    if !(200..300).contains(&a.status) || fails.is_some() {
        return (How::Unsure, None);
    }
    let ends = f.ends.as_ref().and_then(|p| connections::part(p, &a.headers, &said));
    (How::In, ends.and_then(|e| keys::when(&e)))
}

/// Asks an MCP server which tools it has, and another service whether it accepts its key.
pub fn look(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = engine.take_effect(realm, LOOK, "server", HOLD, now)? else { return Ok(false) };
    let id = wish.payload["connection"].as_str().unwrap_or_default().to_owned();
    let prepare = |v: &View| {
        v.as_system(WHY, |v| {
            let Some(c) = v.get::<Connection>(&id)? else { return Ok(None) };
            let keys = connections::open_keys(v, &c)?;
            Ok(Some((connections::service(&c.service)?, keys, c, v.service::<Outside>()?.clone())))
        })
    };
    let ready = engine.look(realm, Actor::nobody("system"), now, prepare)?.0;
    if let Some((f, k, c, net)) = &ready
        && let Some(path) = &f.check
    {
        let ask = |key: &Option<String>| check(&*net.0, f, path, c, key.as_deref());
        let first = ask(&k.key);
        let ((mut how, ends), went) = match &k.before {
            Some(_) => keys::either(first, |x| x.0, || Ok(ask(&k.before)))?,
            None => (first, None),
        };
        if went == Some(Went::Neither) {
            how = How::Refused;
        }
        let mark = k.mark.clone();
        engine.system(realm, "connections.checked", now, move |tx| {
            if let Some(went) = went {
                connections::key_went(tx, &id, mark.as_deref(), went)?;
            }
            match how {
                How::In => connections::checked(tx, &id, None, ends)?,
                How::Refused => connections::checked(tx, &id, Some("It does not accept the key."), None)?,
                How::Lacks | How::Unsure => {}
            }
            Ok(Value::Null)
        })?;
    } else if let Some((f, k, c, net)) = ready {
        let tools = |key: Option<&str>| tools_of(&*net.0, &f, &c, key);
        let how = |x: &Listed| match x {
            Ok(_) => How::In,
            Err((_, true)) => How::Refused,
            Err(_) => How::Unsure,
        };
        let first = tools(k.key.as_deref());
        let (said, went) = match &k.before {
            Some(b) => keys::either(first, how, || Ok(tools(Some(b))))?,
            None => (first, None),
        };
        engine.system(realm, "connections.found", now, move |tx| {
            if let Some(went) = went {
                connections::key_went(tx, &id, k.mark.as_deref(), went)?;
            }
            connections::found(tx, &id, said.map_err(|(why, _)| why)).map(|()| Value::Null)
        })?;
    }
    engine.finish_effect(realm, &wish, Value::Null, now)?;
    Ok(true)
}
/// Its tools, or why not, and whether that is because of the key.
type Listed = Result<Vec<Tool>, (String, bool)>;
fn tools_of(net: &dyn outside::Network, f: &File, c: &Connection, key: Option<&str>) -> Listed {
    const MOST: usize = 200;
    let headers = headers(f, key);
    let server = Server { net, url: c.address.as_deref().unwrap_or_default(), headers: &headers };
    let mut found = Vec::new();
    let mut next = json!({});
    loop {
        match server.ask("tools/list", next, &BTreeMap::new()) {
            Err(Trouble::LockedOut) => return Err(("It does not accept the key.".into(), true)),
            Err(Trouble::Refused(why) | Trouble::Away(why) | Trouble::Said(why) | Trouble::Unknown(why)) => {
                return Err((why, false));
            }
            Ok(v) => {
                found.extend(v["tools"].as_array().into_iter().flatten().filter_map(tool));
                match v["nextCursor"].as_str().filter(|_| found.len() < MOST) {
                    Some(n) => next = json!({ "cursor": n }),
                    None => break,
                }
            }
        }
    }
    found.truncate(MOST);
    Ok(found)
}
fn tool(t: &Value) -> Option<Tool> {
    let name = t["name"].as_str().filter(|n| !n.is_empty() && n.len() <= 128)?;
    let input = if t["inputSchema"].is_object() { t["inputSchema"].clone() } else { json!({ "type": "object" }) };
    mcp::headers(&input, &Value::Null)?;
    Some(Tool {
        name: name.into(),
        about: expr::cut(t["description"].as_str().or(t["title"].as_str()).unwrap_or_default(), 4_000),
        changes: t["annotations"]["readOnlyHint"] != true,
        allowed: false,
        differs: false,
        input,
    })
}

/// The tools of connections that fit some words, for an agent that looks for one.
pub(crate) fn fitting(v: &View, me: &Actor, words: &[String]) -> Result<Vec<(usize, String, String)>, Fault> {
    let mut out = Vec::new();
    for c in v.as_system(WHY, |v| v.list::<Connection>(&(), None, usize::MAX))?.items {
        if v.level_for(me, &connections::place(&c.id))? < Level::Read {
            continue;
        }
        for t in c.tools.iter().filter(|t| t.allowed) {
            let name = format!("@{}.{}", c.id, t.name);
            if me.caps.iter().any(|cap| !cap.allows(&name)) {
                continue;
            }
            let (low, about) = (name.to_lowercase(), format!("{} {} {}", c.service, c.name, t.about).to_lowercase());
            let score = |w: &String| if low.contains(w.as_str()) { 3 } else { usize::from(about.contains(w.as_str())) };
            let score: usize = words.iter().map(score).sum();
            if score > 0 {
                out.push((score, name.clone(), format!("{name}: {}\nTakes: {}\n\n", t.about, t.input)));
            }
        }
    }
    Ok(out)
}
/// Whether the place of a run is there, for the outbox.
pub(crate) fn wished(tx: &mut Tx, w: &Wish, run: &str) -> Result<(), Fault> {
    let place = tx.get::<Run>(&run.to_owned())?.map_or_else(|| connections::place("none"), |r| r.place);
    tx.effect(REACH, &place, serde_json::to_value(w)?, tx.now()).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_says_only_what_the_tool_takes() {
        let f = connections::service("jira").unwrap();
        let t = f.tools.iter().find(|t| t.name == "comment").unwrap();
        let input = json!({ "issue": "../../admin?x", "body": "He said \"no\"", "more": "x" });
        let a = request(&f, t, "https://x.example", Some("a@b.c:k"), &input).unwrap();
        assert_eq!(a.url, "https://x.example/rest/api/2/issue/..%2F..%2Fadmin%3Fx/comment");
        assert_eq!(a.body.unwrap(), r#"{"body":"He said \"no\""}"#);
        assert_eq!(a.headers["authorization"], "Basic YUBiLmM6aw==");
        assert!(
            request(&f, t, "https://x.example", None, &json!({ "issue": "A-1" })).unwrap_err().starts_with("Give body")
        );
        let f = connections::service("slack").unwrap();
        let t = &f.tools[0];
        let a = request(&f, t, "https://x.example", None, &json!({ "channel": "C1", "text": "Hi" })).unwrap();
        assert_eq!(a.body.unwrap(), r#"{"channel":"C1","text":"Hi"}"#);
    }

    #[test]
    fn an_answer_is_cut_down_to_what_is_worth_reading() {
        let mut v = json!({ "items": [{ "title": "A", "url": "x", "user": { "login": "ana", "id": 4 } }], "more": 1, "body": null });
        only(&mut v, &["items", "title", "user", "login", "body"].map(String::from));
        assert_eq!(v, json!({ "items": [{ "title": "A", "user": { "login": "ana" } }] }));
    }
}
