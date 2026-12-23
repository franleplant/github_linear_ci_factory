//! What happened, for anyone who wants to catch up or keep watch (MCP-5, MCP-11).

use kernel::tx::Happened;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub fn register(r: Registry) -> Registry {
    r.query::<List>()
}

/// One thing that happened, with who did it and how.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Change {
    /// The position in the organization's history. Changes made together have the same one.
    pub seq: u64,
    /// Milliseconds since 1970.
    pub at: u64,
    pub kind: String,
    /// What it happened to, such as `ticket:k3f9`.
    pub subject: String,
    /// The place it belongs to, such as `team:core`.
    pub place: Scope,
    /// Who did it. Empty for something Plumbline did by itself.
    pub by: String,
    /// Who asked an agent to do it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
    /// `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`.
    pub route: String,
    /// The run it came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// It came from a run that had read or executed untrusted content.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub untrusted: bool,
    pub data: Value,
}
impl From<Happened> for Change {
    fn from(h: Happened) -> Self {
        Change {
            seq: h.seq,
            at: h.at,
            kind: h.event.kind,
            subject: h.event.subject,
            place: h.event.scope,
            by: h.actor.member,
            asked_by: h.actor.asked_by,
            route: h.actor.route,
            run: h.actor.run,
            untrusted: h.event.untrusted,
            data: h.event.data,
        }
    }
}

pub struct List;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// Changes after this position, oldest first. Left out, it answers the most recent ones, newest first.
    #[serde(default)]
    pub after: Option<u64>,
    /// Only changes to this object, such as `ticket:k3f9`.
    #[serde(default)]
    pub subject: Option<String>,
    /// Only these kinds, such as `ticket.claimed`. A kind that ends in a dot stands for all that start with it.
    #[serde(default)]
    pub kinds: Vec<String>,
    /// 50 if left out, 200 at most.
    #[serde(default)]
    pub limit: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Changes {
    pub changes: Vec<Change>,
    /// Everything up to here was looked at. Pass it as `after` to go on from here, now or later.
    pub reached: u64,
    /// There is more after `reached` already.
    pub more: bool,
}
impl Operation for List {
    const NAME: &'static str = "activity.list";
    const TITLE: &'static str = "Activity";
    const ABOUT: &'static str = "What happened in the organization, with who did it and through which route. Ask again with the position it reached to catch up without missing anything.";
    type In = ListIn;
    type Out = Changes;
}

/// How much of the history one request looks through.
const LOOK: usize = 2000;
const STEP: usize = 200;

impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Changes, Fault> {
        let limit = i.limit.unwrap_or(50).clamp(1, 200);
        let wanted = |c: &Change| {
            i.subject.as_ref().is_none_or(|s| *s == c.subject)
                && (i.kinds.is_empty()
                    || i.kinds.iter().any(|k| *k == c.kind || (k.ends_with('.') && c.kind.starts_with(k.as_str()))))
        };
        let end = v.position()?;
        let mut found: Vec<Change> = Vec::new();
        let Some(from) = i.after else {
            if let Some(subject) = &i.subject {
                let all = v.history(subject, None, LOOK)?;
                let changes = all.into_iter().map(Change::from).filter(&wanted).take(limit).collect();
                return Ok(Changes { changes, reached: end, more: false });
            }
            // Backwards from the end, a stretch at a time.
            let mut to = end;
            let first = end.saturating_sub(LOOK as u64);
            while to > first && found.len() < limit {
                let start = to.saturating_sub(STEP as u64);
                let (seen, _) = v.events(start, (to - start) as usize)?;
                found.extend(seen.into_iter().map(Change::from).filter(&wanted).rev());
                to = start;
            }
            found.truncate(limit);
            return Ok(Changes { changes: found, reached: end, more: false });
        };
        let mut reached = from;
        while reached < end && ((reached - from) as usize) < LOOK && found.len() < limit {
            let (seen, at) = v.events(reached, STEP)?;
            for c in seen.into_iter().map(Change::from).filter(&wanted) {
                // Changes made together stay together, so a page can be a little over its limit.
                if found.len() >= limit && found.last().is_some_and(|l| l.seq != c.seq) {
                    let reached = found.last().map_or(from, |l| l.seq);
                    return Ok(Changes { changes: found, reached, more: true });
                }
                found.push(c);
            }
            reached = at;
        }
        Ok(Changes { changes: found, reached, more: reached < end })
    }
}
