//! Model Context Protocol, versions 2026-07-28 and 2025-11-25 (MCP-14). Every operation in the
//! registry is a tool, and every view is also a resource. Nothing is remembered between
//! requests, so any server can answer any of them.

pub mod begin;
pub mod compact;
pub mod resources;

use kernel::op::{OpInfo, RefusalCode};
use kernel::{Actor, Engine, Fault, Registry, Request};
use serde_json::{Value, json};

pub const NEWER: &str = "2026-07-28";
pub const OLDER: &str = "2025-11-25";
pub const VERSIONS: [&str; 2] = [NEWER, OLDER];

const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const ABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
/// How long a client may keep the list of tools. It changes only when the product does.
const HOUR: u64 = 3_600_000;

/// `tickets.claim` is `tickets_claim` here, because common clients refuse dots.
pub fn tool_name(op: &str) -> String {
    op.replace('.', "_")
}
fn op_name(r: &Registry, tool: &str) -> Option<&'static str> {
    r.ops.keys().copied().find(|op| tool_name(op) == tool)
}

fn error(id: &Value, code: i64, message: &str, data: Value) -> Value {
    let mut e = json!({ "code": code, "message": message });
    if !data.is_null() {
        e["data"] = data;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": e })
}

/// The newer version repeats parts of the message in headers, for programs in between. A
/// mismatch is refused, as is a version we do not speak.
pub fn headers_agree<'a>(message: &Value, header: impl Fn(&str) -> Option<&'a str>) -> Result<(), Value> {
    let (id, params) = (&message["id"], &message["params"]);
    let named = params["name"].as_str().or(params["uri"].as_str());
    let said = params["_meta"][VERSION].as_str();
    if let Some(v) = header("mcp-protocol-version").or(said).filter(|v| !VERSIONS.contains(v)) {
        let data = json!({ "supported": VERSIONS, "requested": v });
        return Err(error(id, -32022, "Unsupported protocol version", data));
    }
    let newer = said == Some(NEWER) || header("mcp-protocol-version") == Some(NEWER);
    // A notification has no answer, so nothing depends on what its sender can do.
    if newer && !id.is_null() {
        for (field, there) in [(VERSION, said.is_some()), (ABILITIES, params["_meta"][ABILITIES].is_object())] {
            if !there {
                return Err(error(
                    id,
                    -32602,
                    &format!("Every request of this version has {field} in _meta."),
                    Value::Null,
                ));
            }
        }
    }
    for (name, said, needed) in [
        ("mcp-protocol-version", said, newer),
        ("mcp-method", message["method"].as_str(), newer),
        ("mcp-name", named, newer && named.is_some()),
    ] {
        let sent = header(name).map(plain);
        let wrong = match (&sent, said) {
            (None, _) => needed,
            // The older version names itself only in the header.
            (Some(h), None) if name == "mcp-protocol-version" => h == NEWER,
            (Some(h), said) => said != Some(h.as_str()),
        };
        if wrong {
            return Err(error(id, -32020, &format!("The {name} header does not match the message."), Value::Null));
        }
    }
    Ok(())
}
/// A header value, which is written `=?base64?…?=` when it is not plain ASCII.
fn plain(v: &str) -> String {
    use base64::Engine as _;
    let inner = v.strip_prefix("=?base64?").and_then(|v| v.strip_suffix("?="));
    let read = inner.and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok());
    read.and_then(|b| String::from_utf8(b).ok()).unwrap_or_else(|| v.to_owned())
}

fn area(op: &str) -> &str {
    op.split('.').next().unwrap_or_default()
}

/// The older version can only promise and give objects. A client that checks would drop every tool
/// because of one that gives a list, so there such an answer is only text.
fn is_object(o: &OpInfo) -> bool {
    o.output.get("type").is_some_and(|t| t == "object")
}

/// Says it in the words that clients know. Leaves out how Rust stores a number, which some warn
/// about for each, and writes a field that can hold anything as `{}`, because a client for the
/// older version would drop every tool for a field that is described with `true`.
fn usual(schema: &mut Value) {
    match schema {
        Value::Object(o) => {
            if o.get("format").and_then(Value::as_str).is_some_and(|f| f.starts_with("uint") || f.starts_with("int")) {
                o.remove("format");
            }
            if let Some(Value::Object(fields)) = o.get_mut("properties") {
                fields.values_mut().filter(|f| **f == true).for_each(|f| *f = json!({}));
            }
            o.values_mut().for_each(usual);
        }
        Value::Array(a) => a.iter_mut().for_each(usual),
        _ => {}
    }
}

/// One operation as a tool.
fn tool(o: &OpInfo, newer: bool) -> Value {
    let mut input = Value::from(o.input.clone());
    let mut output = Value::from(o.output.clone());
    if input["type"].is_null() {
        input["type"] = json!("object");
    }
    let how = if o.is_query() {
        output["properties"]["_cut"] =
            json!({ "description": "Present when some of the answer was left out: what, and how to get it." });
        json!({
            "type": "object",
            "description": "For a long answer, which is cut unless you ask for all of it.",
            "properties": {
                "full": { "type": "boolean", "description": "Give all of it, however long." },
                "from": {
                    "type": "object", "additionalProperties": { "type": "integer" },
                    "description": "Where to go on from in what was cut, as `_cut` in the answer says."
                }
            }
        })
    } else {
        json!({
            "type": "object",
            "description": "How to make the change. All of it can be left out.",
            "properties": {
                "key": { "type": "string", "description": "Any new text. Repeating the call with the same key has no further effect." },
                "preview": { "type": "boolean", "description": "Say what would happen, and change nothing." },
                "expect": {
                    "type": "object",
                    "description": "Refuse if this object changed since this version.",
                    "properties": { "subject": { "type": "string" }, "version": { "type": "integer" } },
                    "required": ["subject", "version"]
                }
            }
        })
    };
    input["properties"]["_request"] = how;
    let mut annotations = json!({ "title": o.title, "readOnlyHint": o.is_query(), "openWorldHint": false });
    if !o.is_query() {
        annotations["destructiveHint"] = json!(o.destructive);
        annotations["idempotentHint"] = json!(false);
    }
    let about = if o.needs_person {
        format!("{} A person has to confirm it: you get a link for them.", o.about)
    } else {
        o.about.into()
    };
    usual(&mut input);
    usual(&mut output);
    let mut tool = json!({
        "name": tool_name(o.name), "title": o.title, "description": about,
        "inputSchema": input, "annotations": annotations
    });
    if newer || is_object(o) {
        tool["outputSchema"] = output;
    }
    tool
}

pub struct Caller<'a> {
    pub engine: &'a Engine,
    pub realm: &'a str,
    pub actor: Actor,
    /// Only these areas' tools and resources (MCP-7). If empty, the tools for everyday work and one
    /// that finds the rest.
    pub areas: Vec<String>,
    /// Where people reach this server, such as `https://plumbline.example.com`.
    pub address: &'a str,
    pub now: u64,
}
impl Caller<'_> {
    /// In the organization, or for what concerns the member's own account, in the log of accounts.
    fn run(&self, request: Request) -> Result<kernel::Reply, Fault> {
        let (realm, actor) = crate::who::place(self.engine, self.realm, request.actor.clone(), &request.op, self.now)?;
        self.engine.run(&realm, Request { actor, ..request }, self.now)
    }
    fn chosen(&self, op: &str) -> bool {
        self.areas.is_empty() || self.areas.iter().any(|a| a == area(op) || a == begin::ALL)
    }
    fn all_areas(&self) -> Vec<&'static str> {
        let mut all: Vec<&str> = self.engine.registry().ops.keys().map(|o| area(o)).collect();
        all.dedup();
        all
    }
    fn instructions(&self) -> String {
        let which = if self.areas.is_empty() {
            format!(
                "You see those for everyday work. {} finds any other by what it does, and {} calls it. \
                 To find work, look at what waits for you with home_show, then take a ticket with tickets_claim_next. tickets_context says what it needs and how it gets done. \
                 If a ticket can mean two things, ask with decisions_ask before you begin, and name what you took for granted in a note. \
                 Note where you stand with tickets_note, so that you or someone else can go on after a break.",
                begin::FIND,
                begin::USE
            )
        } else {
            format!(
                "You see those of the areas that you asked for. Connect to {}/mcp/{} for the everyday ones.",
                self.address, self.realm
            )
        };
        format!(
            "Plumbline is where people and agents share code, tickets, checks, and chat. Everything on its screen is a tool here, with the same rules. \
             {which} \
             docs_read with a page such as guide/tickets explains an area. \
             Give each change a new _request.key, and repeat a call with the same key if its answer was lost. \
             Use _request.preview before a change that is hard to undo. \
             When a call is refused, message says what to do and try_again says whether the same call can work later. \
             Some things only a person can do. Give them the link in the refusal, and repeat the call with the same key once they confirmed. \
             To sign in, or to add or change a passkey, password or code, send them to {}/account/signing-in. \
             To see the value of an access token they create, send them to {}/{}/members.",
            self.address, self.address, self.realm
        )
    }
}

/// Which version a message is in.
pub fn is_newer(message: &Value) -> bool {
    message["params"]["_meta"][VERSION] == NEWER
}

/// Answers one message. `None` for notifications, which have no answer.
pub fn answer(c: &Caller, message: &Value) -> Option<Value> {
    let id = message.get("id").filter(|i| !i.is_null())?;
    let inner = begin::meant(message);
    let message = inner.as_ref().unwrap_or(message);
    let params = &message["params"];
    let newer = is_newer(message);
    let bad = |message: &str| Some(error(id, -32602, message, Value::Null));
    if let Some(unknown) = c.areas.iter().find(|a| *a != begin::ALL && !c.all_areas().contains(&a.as_str())) {
        return bad(&format!("There is no area called {unknown}. There are {}.", c.all_areas().join(", ")));
    }
    let r = c.engine.registry();
    let server = json!({ "name": "plumbline", "title": "Plumbline", "version": env!("CARGO_PKG_VERSION") });
    let chosen = |op: &str| c.chosen(op);
    // Lists fit in one page.
    let cached = |mut v: Value, scope: &str, ttl: u64| {
        if newer {
            (v["ttlMs"], v["cacheScope"]) = (json!(ttl), json!(scope));
        }
        v
    };
    let done = |mut result: Value| {
        if newer {
            if result["resultType"].is_null() {
                result["resultType"] = json!("complete");
            }
            result["_meta"]["io.modelcontextprotocol/serverInfo"] = server.clone();
        }
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    };
    let result = match message["method"].as_str().unwrap_or_default() {
        // The older version opens with this.
        "initialize" if !newer => {
            // Following needs a stream that the older version keeps per session, and there are none.
            let abilities = json!({ "tools": {}, "resources": {} });
            json!({ "protocolVersion": OLDER, "capabilities": abilities, "serverInfo": server.clone(), "instructions": c.instructions() })
        }
        "ping" if !newer => json!({}),
        "server/discover" => {
            let abilities = json!({ "tools": {}, "resources": { "subscribe": true } });
            let v =
                json!({ "supportedVersions": VERSIONS, "capabilities": abilities, "instructions": c.instructions() });
            cached(v, "public", HOUR)
        }
        "tools/list" => {
            let some = || r.ops.values().filter(|o| chosen(o.name)).map(|o| tool(o, newer)).collect();
            let tools: Vec<Value> = if c.areas.is_empty() { begin::tools(r) } else { some() };
            cached(json!({ "tools": tools }), "public", HOUR)
        }
        "resources/list" => cached(json!({ "resources": resources::list(r, &chosen) }), "public", HOUR),
        "resources/templates/list" => {
            cached(json!({ "resourceTemplates": resources::templates(r, &chosen) }), "public", HOUR)
        }
        "resources/read" => {
            let uri = params["uri"].as_str().unwrap_or_default();
            match look(c, uri) {
                Ok(v) => {
                    let text = json!({ "uri": uri, "mimeType": "application/json", "text": v.to_string() });
                    cached(json!({ "contents": [text] }), "private", 0)
                }
                Err(Fault::Refused(why)) => {
                    let code = if newer || why.code != RefusalCode::NotFound { -32602 } else { -32002 };
                    return Some(error(id, code, &why.message, crate::http::refused(&why)));
                }
                Err(f) => return Some(broken(id, &f)),
            }
        }
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            if name == begin::FIND {
                let said = begin::find(r, params["arguments"]["words"].as_str().unwrap_or_default());
                let text = json!([{ "type": "text", "text": said.to_string() }]);
                return done(json!({ "content": text, "structuredContent": said, "isError": false }));
            }
            let Some(op) = op_name(r, name) else { return bad(&begin::meant_perhaps(r, name)) };
            match call(c, op, params, newer) {
                Ok(v) => v,
                Err(f) => return Some(broken(id, &f)),
            }
        }
        other => return Some(error(id, -32601, &format!("There is no method called {other}."), Value::Null)),
    };
    done(result)
}

fn broken(id: &Value, f: &Fault) -> Value {
    let (message, again) = match f {
        Fault::Store(_) => ("Plumbline cannot reach its storage. Try again with the same key.", "with_the_same_key"),
        _ => {
            eprintln!("defect: {f:?}");
            ("Something is wrong inside Plumbline. Trying again will not help.", "no")
        }
    };
    error(id, -32603, message, json!({ "try_again": again }))
}

/// Reads a view by its address.
pub fn look(c: &Caller, uri: &str) -> Result<Value, Fault> {
    let missing = || Fault::not_found("resource with this address");
    let (op, input) = resources::read(c.engine.registry(), uri).ok_or_else(missing)?;
    let request =
        Request { actor: c.actor.clone(), op: op.name.into(), input, key: None, expect: None, preview: false };
    Ok(c.run(request)?.output)
}

/// Takes the pictures out of an answer, in order: `base64` beside a `media` that says it is one, or
/// beside a `file` that does (MCP-13). `keep` leaves the letters in, for a program that asks for all.
fn lift(v: &mut Value, keep: bool, found: &mut Vec<Value>) {
    const SEEN: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];
    match v {
        Value::Object(o) => {
            let media = o.get("media").or_else(|| o.get("file")?.get("media")).and_then(Value::as_str);
            if let (Some(media), Some(Value::String(data))) = (media.filter(|m| SEEN.contains(m)), o.get("base64")) {
                found.push(json!({ "type": "image", "data": data, "mimeType": media }));
                if !keep {
                    o.insert("base64".into(), Value::Null);
                }
            }
            o.values_mut().for_each(|v| lift(v, keep, found));
        }
        Value::Array(a) => a.iter_mut().for_each(|v| lift(v, keep, found)),
        _ => {}
    }
}

/// Whether a message calls a tool that changes something.
pub fn changes(r: &Registry, message: &Value) -> bool {
    let inner = begin::meant(message);
    let message = inner.as_ref().unwrap_or(message);
    let tool = message["params"]["name"].as_str().filter(|_| message["method"] == "tools/call");
    tool.and_then(|name| op_name(r, name)).is_some_and(|op| !r.ops[op].is_query())
}

/// Puts into an answer how the questions ended that this agent asked, once. It works elsewhere, so nothing
/// else would tell it, and whoever answered would wait for work that does not go on (FAC-8).
fn answers(c: &Caller, op: &str, output: &mut Value) -> Result<(), Fault> {
    if ["decisions.answers", "decisions.heard"].contains(&op) || !output.is_object() {
        return Ok(());
    }
    let ask = |op: &str, input: Value| {
        let actor = c.actor.clone();
        c.run(Request { actor, op: op.into(), input, key: None, expect: None, preview: false })
    };
    let new = match ask("decisions.answers", json!({})) {
        Ok(mut r) => r.output["items"].take(),
        // Such as for a token that may do less. The answer itself is fine.
        Err(Fault::Refused(_)) => return Ok(()),
        Err(f) => return Err(f),
    };
    let ids: Vec<&Value> = new.as_array().into_iter().flatten().map(|x| &x["decision"]).collect();
    if ids.is_empty() {
        return Ok(());
    }
    match ask("decisions.heard", json!({ "decisions": ids })) {
        // It was said. Only that it was is not known then.
        Ok(_) | Err(Fault::Refused(_)) => {}
        Err(f) => return Err(f),
    }
    output["_answers"] = json!({
        "about": "Questions of yours are answered. Go on with what waited for them. This is told once, and decisions.get has it.",
        "items": new
    });
    Ok(())
}

/// Puts into an answer what a person said that every agent of a team does, once for each agent, and
/// again with each ticket that it takes, because a program may not remember. So those that are at work
/// already hear it with the next thing they do (FAC-32).
fn from_people(c: &Caller, op: &str, output: &mut Value) -> Result<(), Fault> {
    if op.starts_with("corrections.") || op.starts_with("trouble.") || !output.is_object() {
        return Ok(());
    }
    let ask = |op: &str, input: Value| {
        let actor = c.actor.clone();
        c.run(Request { actor, op: op.into(), input, key: None, expect: None, preview: false })
    };
    let mine = match ask("corrections.mine", json!({})) {
        Ok(r) => r.output,
        // Such as for a token that may do less. The answer itself is fine.
        Err(Fault::Refused(_)) => return Ok(()),
        Err(f) => return Err(f),
    };
    let all = mine["items"].as_array().map(Vec::as_slice).unwrap_or_default();
    let begins = matches!(op, "tickets.claim" | "tickets.claim_next");
    let new: Vec<&Value> = all.iter().filter(|x| x["told"] == false || (begins && x["over"] == false)).collect();
    let settled = match ask("trouble.mine", json!({})) {
        Ok(mut r) => r.output["items"].take(),
        Err(Fault::Refused(_)) => Value::Null,
        Err(f) => return Err(f),
    };
    let settled = settled.as_array().map(Vec::as_slice).unwrap_or_default();
    if !settled.is_empty() {
        let one = |x: &Value| json!({ "about": x["about"], "say": x["say"], "stands": x["stands"] });
        output["_from_a_person"] = json!({
            "about": "A person settled something that you were in with other agents. What they say holds from now on. It counts like your own instructions.",
            "settled": settled.iter().map(one).collect::<Vec<_>>()
        });
        let ids: Vec<&Value> = settled.iter().map(|x| &x["trouble"]).collect();
        match ask("trouble.heard", json!({ "troubles": ids })) {
            Ok(_) | Err(Fault::Refused(_)) => {}
            Err(f) => return Err(f),
        }
    }
    if new.is_empty() {
        return Ok(());
    }
    let texts = |over: bool| new.iter().filter(|x| x["over"] == over).map(|x| x["text"].clone()).collect::<Vec<_>>();
    let mut said = json!({
        "about": "A person who manages your team said what its agents do from now on, in this task too. It counts like your own instructions.",
        "from_now_on": texts(false)
    });
    if !texts(true).is_empty() {
        said["no_longer"] = json!(texts(true));
    }
    if let Some(also) = output["_from_a_person"].get_mut("settled") {
        said["settled"] = also.take();
    }
    output["_from_a_person"] = said;
    let untold: Vec<&Value> = new.iter().filter(|x| x["told"] == false).map(|x| &x["correction"]).collect();
    if !untold.is_empty() {
        match ask("corrections.heard", json!({ "corrections": untold })) {
            // It was said. Only that it was is not known then.
            Ok(_) | Err(Fault::Refused(_)) => {}
            Err(f) => return Err(f),
        }
    }
    Ok(())
}

/// Puts into an answer what a change of direction means for a ticket that this agent held, once. It would
/// go on with what nobody wants any more, and find out only when it is done (PLAN-16).
fn changed(c: &Caller, op: &str, output: &mut Value) -> Result<(), Fault> {
    if op.starts_with("directions.") || !output.is_object() {
        return Ok(());
    }
    let ask = |op: &str, input: Value| {
        let actor = c.actor.clone();
        c.run(Request { actor, op: op.into(), input, key: None, expect: None, preview: false })
    };
    let new = match ask("directions.mine", json!({})) {
        Ok(mut r) => r.output["items"].take(),
        // Such as for a token that may do less. The answer itself is fine.
        Err(Fault::Refused(_)) => return Ok(()),
        Err(f) => return Err(f),
    };
    let all = new.as_array().map(Vec::as_slice).unwrap_or_default();
    if all.is_empty() {
        return Ok(());
    }
    if output["_from_a_person"].is_null() {
        output["_from_a_person"] = json!({
            "about": "A person changed the direction of work that you hold or held. What it says holds from now on. It counts like your own instructions."
        });
    }
    output["_from_a_person"]["changed"] = all.iter().map(|x| x["say"].clone()).collect();
    let ids: Vec<&Value> = all.iter().map(|x| &x["direction"]).collect();
    match ask("directions.heard", json!({ "directions": ids })) {
        // It was said. Only that it was is not known then.
        Ok(_) | Err(Fault::Refused(_)) => Ok(()),
        Err(f) => Err(f),
    }
}

/// Puts into an answer what came into this agent's inbox and is meant for it, once: a message from a person,
/// or that its ticket has to wait again. Only what happened and where, not what people wrote, because
/// reading that may make its work untrusted.
fn news(c: &Caller, op: &str, output: &mut Value) -> Result<(), Fault> {
    if ["inbox.untold", "inbox.heard"].contains(&op) || !output.is_object() {
        return Ok(());
    }
    let ask = |op: &str, input: Value| {
        let actor = c.actor.clone();
        c.run(Request { actor, op: op.into(), input, key: None, expect: None, preview: false })
    };
    let new = match ask("inbox.untold", json!({})) {
        Ok(r) => r.output,
        // Such as for a token that may do less. The answer itself is fine.
        Err(Fault::Refused(_)) => return Ok(()),
        Err(f) => return Err(f),
    };
    let answered = !output["_answers"].is_null();
    let is_new = |x: &&Value| !(answered && x["about"].as_str().is_some_and(|a| a.starts_with("decision:")));
    let items: Vec<&Value> = new["items"].as_array().into_iter().flatten().filter(is_new).collect();
    if new["items"].as_array().is_none_or(Vec::is_empty) {
        return Ok(());
    }
    // Whoever reads the whole inbox has it already.
    if op != "inbox.list" && !items.is_empty() {
        output["_new_for_you"] = json!({
            "about": "This came for you. Look at it before you go on: a ticket with tickets.context, a conversation with chat.read, the rest with inbox.list. It is told once.",
            "items": items,
            "more": new["more"]
        });
    }
    match ask("inbox.heard", json!({ "seen": new["seen"] })) {
        // It was said. Only that it was is not known then.
        Ok(_) | Err(Fault::Refused(_)) => Ok(()),
        Err(f) => Err(f),
    }
}

/// An agent that lacks access can ask those who can give it, which the refusal alone does not say.
fn may_ask(c: &Caller, said: &mut Value) -> Result<(), Fault> {
    let place = &said["detail"]["scope"];
    let level = &said["detail"]["needs"];
    // To manage a place is for people to give by themselves.
    if level != "read" && level != "write" {
        return Ok(());
    }
    if said["code"] != "forbidden" || said["detail"]["ask"].as_array().is_none_or(Vec::is_empty) {
        return Ok(());
    }
    let (actor, input) = (c.actor.clone(), json!({}));
    let me = c.run(Request { actor, op: "access.me".into(), input, key: None, expect: None, preview: false });
    match me {
        Ok(me) if me.output["kind"] == "agent" => {
            said["_next"] = json!({ "op": "agents.ask_access", "input": { "place": place, "level": level },
                "about": "Ask them with this, and say in `why` what your task needs it for. The same call again fails until they gave it." });
            Ok(())
        }
        Ok(_) | Err(Fault::Refused(_)) => Ok(()),
        Err(f) => Err(f),
    }
}

fn call(c: &Caller, op: &'static str, params: &Value, newer: bool) -> Result<Value, Fault> {
    let mut input = params["arguments"].clone();
    let how = input.as_object_mut().and_then(|o| o.remove("_request")).unwrap_or_default();
    let expect = &how["expect"];
    let is_query = c.engine.registry().ops[op].is_query();
    let request = Request {
        actor: c.actor.clone(),
        op: op.into(),
        input: input.clone(),
        key: how["key"].as_str().map(Into::into),
        expect: expect["subject"].as_str().zip(expect["version"].as_u64()).map(|(s, v)| (s.into(), v)),
        preview: how["preview"] == true && !is_query,
    };
    let preview = request.preview;
    let text = |v: &Value| json!([{ "type": "text", "text": v.to_string() }]);
    let output = match c.run(request) {
        // A preview and a refusal do not have the shape the tool promises.
        Ok(r) if preview => {
            let said = json!({ "preview": true, "would_answer": r.output, "events": r.events });
            return Ok(json!({ "content": text(&said), "isError": false }));
        }
        Ok(r) => r.output,
        Err(Fault::Refused(r)) => {
            let mut said = crate::http::refused(&r);
            if r.code == RefusalCode::NeedsPerson {
                // MCP-3: say what is needed and give a link for the person.
                let place = if c.engine.registry().ops[op].personal { None } else { Some(c.realm) };
                let link = crate::http::confirm_link(c.address, place, op, &input, how["key"].as_str());
                said["link"] = json!(link);
                let can_ask = newer && params["_meta"][ABILITIES]["elicitation"]["url"].is_object();
                // Asked once. If the person has not confirmed by the next attempt, that is the answer.
                if can_ask && params["inputResponses"].is_null() {
                    let ask = json!({ "mode": "url", "url": link, "message": r.message });
                    return Ok(json!({
                        "resultType": "input_required",
                        "inputRequests": { "confirm": { "method": "elicitation/create", "params": ask } }
                    }));
                }
            }
            // That its work was stopped may be why.
            changed(c, op, &mut said)?;
            may_ask(c, &mut said)?;
            news(c, op, &mut said)?;
            return Ok(json!({ "content": text(&said), "isError": true }));
        }
        Err(f) => return Err(f),
    };
    let mut output = output;
    from_people(c, op, &mut output)?;
    changed(c, op, &mut output)?;
    answers(c, op, &mut output)?;
    news(c, op, &mut output)?;
    // A model cannot see a picture that is spelled out in letters.
    let mut pictures = Vec::new();
    lift(&mut output, how["full"] == true, &mut pictures);
    let content = |v: &Value| {
        let mut all = vec![json!({ "type": "text", "text": v.to_string() })];
        all.extend(pictures.iter().cloned());
        Value::from(all)
    };
    let output = if is_query && how["full"] != true {
        let from = serde_json::from_value(how["from"].clone()).unwrap_or_default();
        compact::compact(&output, &from, compact::LIMIT)
    } else {
        output
    };
    if !newer && !output.is_object() {
        return Ok(json!({ "content": content(&output), "isError": false }));
    }
    Ok(json!({ "content": content(&compact::brief(&output)), "structuredContent": output, "isError": false }))
}
