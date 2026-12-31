//! Work that waits for a connected service that does not let agents in or does not answer, for those who manage
//! the connection (FAC-19). However much of it there is, it is one line for each service.

use agents::connections::Connection;
use agents::stopped::{self, Cause, Stops};
use inbox::home::{Action, Need, NeedKind};
use kernel::*;
use serde_json::{Value, json};

pub fn needs(v: &View) -> Result<Vec<Need>, Fault> {
    Ok(stopped::known(v)?.into_iter().map(|(c, s)| line(c, s)).collect())
}
fn line(c: Connection, s: Stops) -> Need {
    let which = json!({ "connection": c.id });
    let act = |op: &str, label: &str, input: &Value| Action {
        label: Some(label.into()),
        ..crate::home::action(op, input.clone())
    };
    let waits = if s.tasks == 1 { "A task waits".into() } else { format!("{} tasks wait", s.tasks) };
    let (title, what, first) = match s.cause {
        Cause::Key => (
            format!("{waits}: {} does not let agents in", c.name),
            "It no longer accepts its key. Enter a new one, and the work goes on by itself.",
            act("connections.connect", "Enter a new key", &which),
        ),
        Cause::Silent => (
            format!("{waits}: {} does not answer", c.name),
            "It is tried again now and then. The work goes on by itself once it answers.",
            act("connections.try_again", "Try it now", &which),
        ),
    };
    Need {
        about: agents::connections::place(&c.id).0,
        title: Some(title),
        place: agents::connections::place(&c.id),
        kind: NeedKind::Failure,
        what: what.into(),
        // Of a key there is nothing more to say.
        said: c.trouble.filter(|_| s.cause == Cause::Silent),
        said_by: None,
        part_of: vec![],
        work: s.tasks,
        serves: None,
        holds_up: s.agents,
        urgent: false,
        due: None,
        since: s.since,
        actions: vec![first, act("connections.go_without", "Go on without it", &which)],
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    }
}
