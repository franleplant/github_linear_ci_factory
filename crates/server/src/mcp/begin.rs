//! What a client gets that names no areas: the tools that everyday work takes, one that finds the
//! others, and one that uses what was found (MCP-7). All of them at once are several megabytes, which
//! is more than any model can hold beside its work.

use super::{ABILITIES, tool, tool_name};
use kernel::Registry;
use kernel::op::OpInfo;
use serde_json::{Value, json};

pub const FIND: &str = "find_tools";
pub const USE: &str = "use_tool";
/// Every tool, for a client that chooses among them by itself.
pub const ALL: &str = "all";

/// In the order that a day of work meets them.
const EVERYDAY: [&str; 43] = [
    "docs.read",
    "home.show",
    "search.find",
    "tickets.ready",
    "tickets.claim_next",
    "tickets.claim",
    "tickets.context",
    "tickets.get",
    "tickets.note",
    "tickets.release",
    "tickets.finish",
    "tickets.list",
    "tickets.like",
    "tickets.create",
    "tickets.update",
    "tickets.link",
    "memory.search",
    "memory.save",
    "code.repositories",
    "code.folder",
    "code.file",
    "code.search",
    "code.edit",
    "pulls.create",
    "pulls.get",
    "pulls.changes",
    "pulls.diff",
    "pulls.threads",
    "pulls.comment",
    "pulls.suggest_reviewers",
    "pulls.ask_review",
    "pulls.approve",
    "pulls.request_changes",
    "pulls.merge",
    "evidence.view",
    "evidence.submit",
    "evidence.link",
    "decisions.ask",
    "decisions.get",
    "chat.channels",
    "chat.read",
    "chat.post",
    "chat.open_direct",
];

/// Without what the answers look like, which takes seven times as much as all the rest.
fn short(o: &OpInfo) -> Value {
    let mut t = tool(o, false);
    if let Some(t) = t.as_object_mut() {
        t.remove("outputSchema");
    }
    t
}

pub fn tools(r: &Registry) -> Vec<Value> {
    let mut all: Vec<Value> = EVERYDAY.iter().filter_map(|name| r.ops.get(name)).map(short).collect();
    all.push(json!({
        "name": FIND, "title": "Find tools",
        "description": format!("There are {} tools here, and you see only those for everyday work. This finds others by what they do, with what each takes. Use them with {USE}.", r.ops.len()),
        "inputSchema": {
            "type": "object",
            "properties": { "words": { "type": "string", "description": "What you want to do, such as `revert a merged change`, or the name of a tool or of an area, such as `workflows`." } },
            "required": ["words"]
        },
        "annotations": { "title": "Find tools", "readOnlyHint": true, "openWorldHint": false }
    }));
    all.push(json!({
        "name": USE, "title": "Use a tool",
        "description": format!("Calls a tool that {FIND} found, by its name. It answers as that tool does."),
        "inputSchema": {
            "type": "object",
            "properties": {
                "name": { "type": "string", "description": "Such as `pulls_revert`." },
                "arguments": { "type": "object", "description": "What that tool takes.", "additionalProperties": true }
            },
            "required": ["name"]
        },
        "annotations": { "title": "Use a tool", "readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": false }
    }));
    all
}

/// The call that a message means: the one inside, for [`USE`].
pub fn meant(message: &Value) -> Option<Value> {
    let params = &message["params"];
    if message["method"] != "tools/call" || params["name"] != USE {
        return None;
    }
    let mut inner = message.clone();
    inner["params"]["name"] = params["arguments"]["name"].clone();
    // Some models write an object as text.
    let given = &params["arguments"]["arguments"];
    let read = given.as_str().and_then(|s| serde_json::from_str(s).ok());
    inner["params"]["arguments"] = read.unwrap_or_else(|| if given.is_null() { json!({}) } else { given.clone() });
    debug_assert!(inner["params"]["_meta"][ABILITIES] == params["_meta"][ABILITIES]);
    Some(inner)
}

fn words(text: &str) -> Vec<String> {
    let all = text.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase);
    all.filter(|w| {
        w.chars().count() > 1
            && !["the", "an", "of", "to", "in", "on", "for", "and", "or", "is", "it", "my"].contains(&w.as_str())
    })
    .collect()
}
/// The same word, or a form of it: `revert` and `reverts`, `merge` and `merged`.
fn alike(a: &str, b: &str) -> bool {
    let same = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count();
    let (short, long) = (a.chars().count().min(b.chars().count()), a.chars().count().max(b.chars().count()));
    a == b || (same >= 4 && same + 1 >= short && long <= same + 4)
}
/// Those that fit best first. A word in the name or title says more than one in the description, and a
/// word that few of them have says more than one that is everywhere.
pub fn found<'a>(r: &'a Registry, text: &str) -> Vec<&'a OpInfo> {
    let asked = words(text);
    let fit = |o: &OpInfo| -> Vec<usize> {
        let (name, title, about) = (words(&o.name.replace('_', " ")), words(o.title), words(o.about));
        let has = |all: &[String], w: &str| all.iter().any(|x| alike(x, w));
        let one =
            |w| 4 * usize::from(has(&name, w)) + 3 * usize::from(has(&title, w)) + 2 * usize::from(has(&about, w));
        asked.iter().map(|w| one(w)).collect()
    };
    let every: Vec<(Vec<usize>, &OpInfo)> = r.ops.values().map(|o| (fit(o), o)).collect();
    let rare = |word: usize| {
        let having = every.iter().filter(|(fits, _)| fits[word] > 0).count().max(1);
        1 + (every.len() / having).ilog2() as usize
    };
    let weights: Vec<usize> = (0..asked.len()).map(rare).collect();
    let sum = |fits: &[usize]| fits.iter().zip(&weights).map(|(f, w)| f * w).sum::<usize>();
    let mut all: Vec<(usize, &OpInfo)> = every.iter().map(|(fits, o)| (sum(fits), *o)).collect();
    all.retain(|(fits, _)| *fits > 0);
    // Of those that fit as well, the shorter description is more about it.
    all.sort_by_key(|(fits, o)| (usize::MAX - fits, o.about.len(), o.name));
    all.into_iter().map(|(_, o)| o).collect()
}

/// The answer of [`FIND`]: the best few with all they take, and more by name.
pub fn find(r: &Registry, text: &str) -> Value {
    const WHOLE: usize = 5;
    const NAMED: usize = 20;
    let name = text.trim().replace('.', "_");
    if let Some(o) = r.ops.values().find(|o| tool_name(o.name) == name) {
        return json!({ "tools": [short_of(o)], "more": [] });
    }
    let line = |o: &OpInfo| json!({ "name": tool_name(o.name), "description": o.about });
    let of_area: Vec<&OpInfo> = r.ops.values().filter(|o| super::area(o.name) == name).collect();
    if !of_area.is_empty() {
        return json!({
            "tools": [], "more": of_area.into_iter().map(line).collect::<Vec<_>>(),
            "next": format!("These are all of {name}. {FIND} with a name says what that one takes."),
        });
    }
    let all = found(r, text);
    if all.is_empty() {
        let mut areas: Vec<&str> = r.ops.keys().map(|o| super::area(o)).collect();
        areas.dedup();
        return json!({ "tools": [], "more": [], "next": format!("Nothing fits these words. Try others, or one of these areas: {}.", areas.join(", ")) });
    }
    json!({
        "tools": all.iter().take(WHOLE).map(|o| short_of(o)).collect::<Vec<_>>(),
        "more": all.iter().skip(WHOLE).take(NAMED).map(|o| line(o)).collect::<Vec<_>>(),
        "next": format!("Call one with {USE}. {FIND} with a name from `more` says what that one takes."),
    })
}
fn short_of(o: &OpInfo) -> Value {
    let mut t = short(o);
    let input = t["inputSchema"].take();
    json!({ "name": t["name"], "description": t["description"], "changes_something": !o.is_query(), "inputSchema": input })
}

/// For a name that no tool has: those it may have meant.
pub fn meant_perhaps(r: &Registry, name: &str) -> String {
    let near: Vec<String> = found(r, &name.replace('_', " ")).into_iter().take(3).map(|o| tool_name(o.name)).collect();
    match near.as_slice() {
        [] => format!("There is no tool called {name}. {FIND} finds one by what it does."),
        _ => format!(
            "There is no tool called {name}. Perhaps you mean {}. {FIND} finds others by what they do.",
            near.join(" or ")
        ),
    }
}
