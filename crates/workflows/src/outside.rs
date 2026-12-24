//! Steps that call an outside service (WF-3, WF-12). A call cannot be part of a commit, so it follows
//! the protocol of `kernel::outbox`: a wish, a call, and a result that is taken once. When a server
//! dies in between, a call that is safe to repeat is made again. Any other becomes unknown.

use crate::definition::{Call, reaches};
use crate::engine::{Attempt, CALL, Doing, call_ended, call_interrupted};
use crate::expr::{self, Piece};
use crate::secrets;
use kernel::policy::Holds;
use kernel::{Engine, Fault, View};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The longest that one call may take, in milliseconds.
pub const PATIENCE: u64 = 60_000;
const HOLD: u64 = PATIENCE + 30_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub method: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub media: String,
    pub body: String,
    /// Those who ask for one name its header, such as the session of an older MCP server.
    pub headers: BTreeMap<String, String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Unanswered {
    /// Whether the service may have received it.
    pub may_have_arrived: bool,
    pub why: String,
}
/// The way out to the network. It does not follow redirects, which could lead to an address that
/// the workflow may not reach.
pub trait Network: Send + Sync {
    fn call(&self, ask: &Ask) -> Result<Answer, Unanswered>;
    /// The same, for a file of any size and kind.
    fn fetch(&self, _: &Ask) -> Result<Fetched, Unanswered> {
        Err(Unanswered { may_have_arrived: false, why: "No files can be brought from here.".into() })
    }
}
/// A file that begins to arrive.
pub struct Fetched {
    pub status: u16,
    /// Where it is instead.
    pub location: Option<String>,
    pub body: Box<dyn std::io::Read + Send>,
}
#[derive(Clone)]
pub struct Outside(pub Arc<dyn Network>);

pub fn call(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = engine.take_effect(realm, CALL, "server", HOLD, now)? else { return Ok(false) };
    let a: Attempt = serde_json::from_value(wish.payload.clone())?;
    let system = || kernel::Actor::nobody("system");
    let live = |v: &View| v.as_system(WHY, |v| Ok(Doing::load(v, &a.run)?.live(&a).is_some()));
    if !engine.look(realm, system(), now, live)?.0 {
        engine.finish_effect(realm, &wish, Value::Null, now)?;
        return Ok(true);
    }
    // Someone took this before and never said what came of it.
    if wish.attempts > 1 {
        let b = a.clone();
        let again = engine.system(realm, "workflows.call_interrupted", now, move |tx| {
            Ok(call_interrupted(tx, &b, "The server making this call stopped.")?.into())
        })?;
        if again.output != true {
            engine.finish_effect(realm, &wish, Value::Null, now)?;
            return Ok(true);
        }
    }
    let b = a.clone();
    let given = engine.system(realm, "workflows.call", now, move |tx| {
        let doing = Doing::load(tx, &b.run)?;
        let Some(i) = doing.live(&b) else { return Ok(Value::Null) };
        Ok(match secrets::give(tx, &doing, i)? {
            Ok(()) => true.into(),
            Err(why) => why.into(),
        })
    })?;
    let ready = match given.output {
        Value::Bool(true) => engine.look(realm, system(), now, |v| v.as_system(WHY, |v| prepare(v, &a)))?.0,
        Value::String(why) => Err(why),
        _ => Err("The run was stopped or paused, so nothing was done.".into()),
    };
    let end = match ready {
        Err(why) => End::Failed { why, output: Value::Null },
        Ok((ask, keep)) => {
            let network = engine.look(realm, system(), now, |v| v.service::<Outside>().cloned())?.0;
            match network.0.call(&ask) {
                Ok(answer) => ended(&answer, keep),
                Err(u) if u.may_have_arrived => End::Unknown(u.why),
                Err(u) => End::Failed { why: u.why, output: Value::Null },
            }
        }
    };
    engine.system(realm, "workflows.call_ended", now, move |tx| {
        match end {
            End::Unknown(why) => {
                call_interrupted(tx, &a, &why)?;
            }
            End::Failed { why, output } => call_ended(tx, &a, false, output, &why, false)?,
            End::Done { ok, output, note, untrusted } => call_ended(tx, &a, ok, output, &note, untrusted)?,
        }
        Ok(Value::Null)
    })?;
    engine.finish_effect(realm, &wish, Value::Null, now)?;
    Ok(true)
}
const WHY: &str = "what a run asked for is carried out by Plumbline itself";

enum End {
    Unknown(String),
    Failed { why: String, output: Value },
    Done { ok: bool, output: Value, note: String, untrusted: bool },
}
fn ended(a: &Answer, keep: bool) -> End {
    let ok = (200..300).contains(&a.status);
    let note = if ok { String::new() } else { format!("The service answered {}.", a.status) };
    if !keep {
        return End::Done { ok, output: json!({ "status": a.status }), note, untrusted: false };
    }
    let text = expr::cut(&a.body, crate::engine::OUTPUT / 4);
    let body =
        if a.media.contains("json") { serde_json::from_str(&text).unwrap_or(Value::String(text)) } else { text.into() };
    // What an outside service says is not to be relied on (ACC-14).
    End::Done { ok, output: json!({ "status": a.status, "body": body }), note, untrusted: true }
}

fn prepare(v: &View, a: &Attempt) -> Result<Result<(Ask, bool), String>, Fault> {
    let doing = Doing::load(v, &a.run)?;
    let Some(i) = doing.live(a) else { return Ok(Err("The run was stopped or paused, so nothing was done.".into())) };
    let step = doing.step(i)?;
    let Some(c) = &step.call else { return Err(Fault::Broken("a call without an address".into())) };
    let mut about = doing.about(Some(i));
    about["secrets"] = json!(secrets::values(v, a)?);
    let policy = v.policy(&doing.run.place)?;
    Ok(build(c, &about, &doing.reach(), &policy, a).map(|ask| (ask, !c.ignore_answer)))
}

fn build(c: &Call, about: &Value, reach: &[String], policy: &Holds, a: &Attempt) -> Result<Ask, String> {
    let url = address(&c.url, about)?;
    let host = url.strip_prefix("https://").and_then(|r| r.split(['/', ':', '?', '#']).next()).unwrap_or_default();
    if !reach.iter().any(|r| reaches(r, host)) {
        return Err(format!("This workflow may not reach {host}. Add it to the hosts it may reach, if it should."));
    }
    if policy.keeps_from(host).is_some() {
        return Err(format!(
            "Policy does not let anything here reach {host}. An administrator can change that under Settings."
        ));
    }
    let method = c.method.clone().unwrap_or_else(|| "GET".into());
    let mut headers = BTreeMap::new();
    for (name, value) in &c.headers {
        let text = match expr::fill(&value.as_str().into(), about)? {
            Value::String(s) => s,
            Value::Null => String::new(),
            v => v.to_string(),
        };
        // A line break would begin a header that the author did not write.
        headers.insert(name.to_ascii_lowercase(), text.replace(['\r', '\n'], " "));
    }
    let body = match &c.body {
        None => None,
        Some(b) => match expr::fill(b, about)? {
            Value::String(s) => Some(s),
            v => {
                headers.entry("content-type".into()).or_insert_with(|| "application/json".into());
                Some(v.to_string())
            }
        },
    };
    if !matches!(method.as_str(), "GET" | "HEAD") {
        // The same for every attempt, so that a service that knows it does the work once.
        let key = format!("{}-{}-{}", a.run, a.at, a.item);
        headers.entry("idempotency-key".into()).or_insert(key);
    }
    Ok(Ask { method, url, headers, body })
}

/// Fills an address in. A value stays inside the part it is written in: it cannot add another
/// part, a parameter, or climb to a parent.
pub fn address(url: &str, about: &Value) -> Result<String, String> {
    let mut out = String::new();
    for p in expr::pieces(url)? {
        match p {
            Piece::Text(t) => out += &t,
            Piece::Value(e) => {
                let text = match expr::value(&e, about) {
                    Value::String(s) => s,
                    Value::Null => String::new(),
                    v => v.to_string(),
                };
                if text == "." || text == ".." {
                    return Err("A value in the address is a dot, which would change where it leads.".into());
                }
                for b in text.bytes() {
                    if b.is_ascii_alphanumeric() || b"-_~.".contains(&b) {
                        out.push(b.into());
                    } else {
                        out += &format!("%{b:02X}");
                    }
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_cannot_change_where_a_call_goes_or_what_it_says() {
        let c = Call {
            url: "https://api.example.com/items/{{ inputs.id }}/close?why={{ inputs.why }}".into(),
            method: Some("POST".into()),
            headers: BTreeMap::from([("Authorization".into(), "Bearer {{ secrets.KEY }}".into())]),
            body: Some(json!({ "why": "{{ inputs.why }}" })),
            ignore_answer: false,
        };
        let about =
            |id: &str, why: &str| json!({ "inputs": { "id": id, "why": why }, "secrets": { "KEY": "k\r\nX: y" } });
        let a = Attempt { run: "r".into(), at: 1, item: 0, attempt: 3 };
        let reach = ["*.example.com".to_owned()];
        let any = Holds { from: vec![] };
        let ask = build(&c, &about("../admin?x=1#", "a&b=c\""), &reach, &any, &a).unwrap();
        assert_eq!(ask.url, "https://api.example.com/items/..%2Fadmin%3Fx%3D1%23/close?why=a%26b%3Dc%22");
        assert_eq!(ask.headers["authorization"], "Bearer k  X: y");
        assert_eq!(ask.body.unwrap(), r#"{"why":"a&b=c\""}"#);
        assert_eq!(ask.headers["idempotency-key"], "r-1-0");
        assert!(build(&c, &about("..", ""), &reach, &any, &a).is_err());
        assert!(build(&c, &about("1", ""), &["example.com".into()], &any, &a).is_err());
    }
}
