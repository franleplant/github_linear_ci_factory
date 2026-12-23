//! What conditions of workflows can read about the subject of an event, as `event.about`. Events only
//! name it. These are the parts with set values: what people wrote stays where it is, because a run and
//! its record can be read by others than those who can read the subject.

use ::pulls::{Pull, State};
use kernel::{Fault, View};
use serde_json::{Value, json};
use tickets::model::Ticket;

pub struct Subjects;
impl workflows::triggers::About for Subjects {
    fn about(&self, v: &View, subject: &str) -> Result<Option<Value>, Fault> {
        if let Some(id) = subject.strip_prefix("pull:").and_then(|id| id.parse::<u64>().ok()) {
            return Ok(v.get::<Pull>(&id)?.map(|p| {
                json!({
                    "state": p.state, "draft": p.state == State::Draft, "repo": p.repo, "into": p.into,
                    "from": p.from.branch, "author": p.author.member, "closes": p.closes,
                })
            }));
        }
        let Some(("ticket", id)) = subject.split_once(':') else { return Ok(None) };
        let Some(t) = v.get::<Ticket>(&id.to_owned())? else { return Ok(None) };
        Ok(Some(json!({
            "type": t.kind, "category": t.category, "status": t.status, "priority": t.priority, "labels": t.labels,
            "assignee": t.assignee, "team": t.team, "project": t.project, "cycle": t.cycle, "parent": t.parent,
            "repositories": t.repositories, "created_by": t.created_by,
        })))
    }
}
