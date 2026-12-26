//! What conditions of workflows can read about the subject of an event, as `event.about`. Events only
//! name it. These are the parts with set values: what people wrote stays where it is, because a run and
//! its record can be read by others than those who can read the subject.

use ::pulls::{Pull, State};
use code::model::{HEADS, Ref, Repo};
use kernel::{Fault, View};
use serde_json::{Value, json};
use tickets::model::Ticket;

pub struct Subjects;
impl workflows::triggers::About for Subjects {
    fn about(&self, v: &View, event: &Value) -> Result<Option<Value>, Fault> {
        let Some(subject) = event["subject"].as_str() else { return Ok(None) };
        if event["kind"] == "check.finished" {
            return checked(v, &event["data"]);
        }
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
        // Those that the event says are new, by their places. All of them, if it does not say.
        let places = event["data"]["labels"].as_array();
        let is_new = |at: usize| places.is_none_or(|p| p.iter().any(|x| x.as_u64() == u64::try_from(at).ok()));
        let new: Vec<&String> = t.labels.iter().enumerate().filter(|(at, _)| is_new(*at)).map(|(_, l)| l).collect();
        Ok(Some(json!({
            "new_labels": if event["kind"] == "ticket.labelled" { json!(new) } else { Value::Null },
            "type": t.kind, "category": t.category, "status": t.status, "priority": t.priority, "labels": t.labels,
            "assignee": t.assignee, "team": t.team, "project": t.project, "cycle": t.cycle, "parent": t.parent,
            "repositories": t.repositories, "created_by": t.created_by,
        })))
    }
}

/// Whether a check was about the newest version of the default branch.
fn checked(v: &View, data: &Value) -> Result<Option<Value>, Fault> {
    let (Some(repo), Some(commit)) = (data["repo"].as_str(), data["commit"].as_str()) else { return Ok(None) };
    let Some(r) = v.get::<Repo>(&repo.to_owned())? else { return Ok(None) };
    let head = v.get::<Ref>(&(r.id, format!("{HEADS}{}", r.default_branch)))?;
    Ok(Some(json!({ "on_default_branch": head.is_some_and(|h| h.target().to_string() == commit) })))
}
