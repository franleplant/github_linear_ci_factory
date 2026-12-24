//! Whether the service works (ADM-12), for whoever uses it. Whoever runs it reads `GET /health`,
//! which says the same (ADM-10).

use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Tells how each part goes at a time. The server gives this, because only it can know.
pub struct Parts(pub Box<dyn Fn(u64) -> Vec<Part> + Send + Sync>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "PartState")]
pub enum How {
    Working,
    Failing,
    /// It began something long ago and has not come back.
    Stuck,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ServicePart")]
pub struct Part {
    /// What people call it.
    pub name: String,
    /// What waits or cannot be done while it does not work.
    pub holds_up: String,
    /// The areas of the product that need it, such as `chat`. Everything, if there are none.
    pub areas: Vec<String>,
    pub state: How,
    /// When it last worked. Nothing if it has not since the server started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_worked: Option<u64>,
}

/// What people see one part as. Several workers can be the same thing to them.
struct Known {
    /// How the names of these workers begin.
    workers: &'static [&'static str],
    name: &'static str,
    holds_up: &'static str,
    areas: &'static [&'static str],
}
const KNOWN: &[Known] = &[
    known(&["database"], "Database", "Nothing can be read or saved.", &[]),
    known(
        &["files"],
        "Files",
        "Files, pictures, recordings and large files cannot be opened or uploaded.",
        &["chat", "docs", "evidence", "exports", "code"],
    ),
    known(
        &["mail", "sending mail", "notices"],
        "Email",
        "Invitations, codes and notifications by email come later.",
        &["inbox", "members"],
    ),
    known(
        &["timers"],
        "Schedules",
        "What is planned for a time starts later: scheduled messages, workflows, reminders and limits.",
        &["workflows", "chat"],
    ),
    known(
        &["workflows."],
        "Workflows",
        "Runs wait, and go on later where they were.",
        &["workflows", "pulls", "queue"],
    ),
    known(&["agents."], "Agents", "Agents wait, and go on later where they were.", &["agents"]),
    known(&["exchanges"], "What agents told each other", "New exchanges are explained later.", &["agents", "activity"]),
    known(
        &["connections.", "programs"],
        "Connected programs",
        "What other programs offer is not looked up again.",
        &["programs", "agents"],
    ),
    known(&["shared channels"], "Shared channels", "Messages to and from other organizations come later.", &["chat"]),
    known(
        &["code.", "tidying", "mirrors", "pictures"],
        "Repositories",
        "Searching in code, mirrors and pictures of pages are not up to date. Git works.",
        &["code"],
    ),
    known(
        &["advisories", "licenses"],
        "Known weaknesses",
        "What is published about packages is not compared yet.",
        &["code"],
    ),
    known(
        &["search", "answers", "suggestions"],
        "Search",
        "What changed just now may not be found, and answers come later.",
        &["search"],
    ),
    known(&["inbox"], "Inbox", "What needs you may be missing from the list for a while.", &["home", "inbox"]),
    known(&["imports"], "Imports", "Imports go on later where they were.", &["imports"]),
    known(&["exports"], "Exports", "Exports take longer to make.", &["exports"]),
    known(&["sample"], "Sample project", "The sample project takes longer to make.", &["start"]),
    known(
        &["follow"],
        "News",
        "Everything that follows from a change comes later: search, the inbox and what others are told.",
        &["home", "inbox", "search"],
    ),
    known(&["outgoing"], "Outgoing web requests", "Other services hear about changes later.", &["outgoing"]),
    known(&["put_again"], "After an update", "Some lists of older things are not complete until this is done.", &[]),
    known(&["accounts", "erasing"], "Accounts", "Changes to an account reach its organizations later.", &["members"]),
    known(
        &["conformance"],
        "Checking Plumbline against its own model",
        "A mistake in Plumbline itself is noticed later. Nothing else waits for it.",
        &["organization"],
    ),
];
const fn known(
    workers: &'static [&'static str],
    name: &'static str,
    holds_up: &'static str,
    areas: &'static [&'static str],
) -> Known {
    Known { workers, name, holds_up, areas }
}

/// What a worker is to people, or None if nobody gave it words.
pub fn is_known(worker: &str) -> bool {
    KNOWN.iter().any(|k| k.workers.iter().any(|w| worker.starts_with(w)))
}
/// One part for all workers that are the same to people. It is as well as the worst of them, and
/// last worked when all of them did.
pub fn told(workers: &[(String, How, Option<u64>)]) -> Vec<Part> {
    let mut parts = Vec::new();
    for k in KNOWN {
        let mine = workers.iter().filter(|(w, ..)| k.workers.iter().any(|p| w.starts_with(p)));
        let Some((state, last_worked)) =
            mine.map(|(_, state, at)| (*state, *at)).reduce(|a, b| (a.0.max(b.0), a.1.min(b.1)))
        else {
            continue;
        };
        let areas = k.areas.iter().map(|a| (*a).to_owned()).collect();
        parts.push(Part { name: k.name.into(), holds_up: k.holds_up.into(), areas, state, last_worked });
    }
    parts
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StatusIn")]
pub struct GetIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ServiceStatus")]
pub struct Status {
    pub all_working: bool,
    pub parts: Vec<Part>,
}
operation!(Get: GetIn => Status, "status.get", "Status", "Whether each part of the service works, and what waits while one does not. Anyone can read it.");
impl Query for Get {
    fn run(v: &View, _: GetIn) -> Result<Status, Fault> {
        let parts = v.service::<Parts>().map(|p| (p.0)(v.now())).unwrap_or_default();
        Ok(Status { all_working: parts.iter().all(|p| p.state == How::Working), parts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_as_well_as_the_worst_of_its_workers() {
        let w = |name: &str, state, at| (name.to_owned(), state, at);
        let parts = told(&[
            w("agents.think.1", How::Working, Some(9)),
            w("agents.think.2", How::Stuck, Some(3)),
            w("agents.act.1", How::Failing, None),
            w("search", How::Working, Some(5)),
        ]);
        let said: Vec<_> = parts.iter().map(|p| (p.name.as_str(), p.state, p.last_worked)).collect();
        assert_eq!(said, [("Agents", How::Stuck, None), ("Search", How::Working, Some(5))]);
    }
}
