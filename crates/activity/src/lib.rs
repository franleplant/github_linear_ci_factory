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
#[schemars(rename = "ActivityChange")]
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
    /// They agreed to do what a model suggested.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suggested: bool,
    /// The program that acted for the member, for `access.who`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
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
            suggested: h.actor.suggested.is_some(),
            client: h.actor.client,
            route: h.actor.route,
            run: h.actor.run,
            untrusted: h.event.untrusted,
            data: h.event.data,
        }
    }
}

/// Whose work it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Whose {
    People,
    Agents,
    /// What Plumbline does by itself.
    Plumbline,
}

pub struct List;
#[derive(Default, Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// Changes after this position, oldest first. Left out, it answers the most recent ones, newest first.
    #[serde(default)]
    pub after: Option<u64>,
    /// Changes before this position, newest first. Pass `earlier` of the page before.
    #[serde(default)]
    pub before: Option<u64>,
    /// Only changes to this object, such as `ticket:k3f9`.
    #[serde(default)]
    pub subject: Option<String>,
    /// Only these kinds, such as `ticket.claimed`. A kind that ends in a dot stands for all that start with it.
    #[serde(default)]
    pub kinds: Vec<String>,
    /// Only what this member did.
    #[serde(default)]
    pub by: Option<String>,
    /// Only what people did, or agents, or Plumbline by itself.
    #[serde(default)]
    pub whose: Option<Whose>,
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
    /// Pass it as `before` to look further back. Absent at the beginning, and when reading forwards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub earlier: Option<u64>,
    /// What is part of a larger piece of work here: a pull request of the one ticket that it closes, and a question of
    /// the ticket or pull request that it is about. Read together they say what became of that work.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PartOf>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PartOf {
    /// Such as `pull:12`.
    pub part: String,
    /// Such as `ticket:k3f9`.
    pub of: String,
}
/// Says what something is part of, if the reader can see that. `crates/app` fills it in.
pub struct Whole(pub fn(&View, &str) -> Result<Option<String>, Fault>);
fn parts(v: &View, changes: &[Change]) -> Result<Vec<PartOf>, Fault> {
    let Ok(whole) = v.service::<Whole>() else { return Ok(vec![]) };
    let mut all = Vec::new();
    for part in changes.iter().map(|c| &c.subject).collect::<std::collections::BTreeSet<_>>() {
        if let Some(of) = (whole.0)(v, part)? {
            all.push(PartOf { part: part.clone(), of });
        }
    }
    Ok(all)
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

/// The changes that were asked for, up to the limit.
struct Page<'a> {
    asked: &'a ListIn,
    limit: usize,
    found: Vec<Change>,
}
impl Page<'_> {
    /// Takes it if it is wanted. False if it is for another page. Changes made together stay
    /// together, so a page can be a little over its limit.
    fn take(&mut self, v: &View, h: Happened) -> Result<bool, Fault> {
        let c = Change::from(h);
        if !self.wants(v, &c)? {
            return Ok(true);
        }
        if self.found.len() >= self.limit && self.found.last().is_some_and(|l| l.seq != c.seq) {
            return Ok(false);
        }
        self.found.push(c);
        Ok(true)
    }
    fn wants(&self, v: &View, c: &Change) -> Result<bool, Fault> {
        let i = self.asked;
        let kind = |k: &String| *k == c.kind || (k.ends_with('.') && c.kind.starts_with(k.as_str()));
        if i.subject.as_ref().is_some_and(|s| *s != c.subject)
            || i.by.as_ref().is_some_and(|b| *b != c.by)
            || !(i.kinds.is_empty() || i.kinds.iter().any(kind))
        {
            return Ok(false);
        }
        Ok(match i.whose {
            None => true,
            Some(Whose::Plumbline) => c.route == "system",
            Some(whose) if c.route != "system" => {
                v.get::<Member>(&c.by)?.is_some_and(|m| m.is_agent() == (whose == Whose::Agents))
            }
            Some(_) => false,
        })
    }
    fn last(&self) -> Option<u64> {
        self.found.last().map(|c| c.seq)
    }
}

impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Changes, Fault> {
        let end = v.position()?;
        let limit = i.limit.unwrap_or(50).clamp(1, 200);
        let mut page = Page { asked: &i, limit, found: Vec::new() };
        let Some(from) = i.after else {
            let earlier = backwards(v, &mut page, i.before.unwrap_or(end + 1).min(end + 1))?;
            let parts = parts(v, &page.found)?;
            return Ok(Changes { changes: page.found, reached: end, more: false, earlier, parts });
        };
        if i.before.is_some() {
            return Err(Fault::invalid("Send `after` to read forwards or `before` to read backwards, not both."));
        }
        let mut reached = from;
        while reached < end && ((reached - from) as usize) < LOOK && page.found.len() < limit {
            let (seen, at) = v.events(reached, STEP)?;
            for h in seen {
                if !page.take(v, h)? {
                    let reached = page.last().unwrap_or(from);
                    let parts = parts(v, &page.found)?;
                    return Ok(Changes { changes: page.found, reached, more: true, earlier: None, parts });
                }
            }
            reached = at;
        }
        let parts = parts(v, &page.found)?;
        Ok(Changes { changes: page.found, reached, more: reached < end, earlier: None, parts })
    }
}

/// Fills the page from just before a position, and says where the next one starts.
fn backwards(v: &View, page: &mut Page, before: u64) -> Result<Option<u64>, Fault> {
    if let Some(subject) = &page.asked.subject {
        let all = v.history(subject, Some(before), LOOK)?;
        let next = if all.len() < LOOK { None } else { all.last().map(|h| h.seq) };
        let mut at: Vec<u64> = all.iter().map(|h| h.seq).collect();
        at.dedup();
        for seq in at {
            // From the log, which has what was done together in the order it was done.
            for h in v.events(seq - 1, 1)?.0 {
                if !page.take(v, h)? {
                    return Ok(page.last());
                }
            }
        }
        return Ok(next);
    }
    if let Some(by) = &page.asked.by {
        // What one of many did can lie far apart, so nothing else is looked through.
        let mut next = Some(before);
        for _ in 0..LOOK / STEP {
            let Some(at) = next.filter(|_| page.found.len() < page.limit) else { break };
            let (seen, earlier) = v.done_by(by, at, STEP)?;
            for h in seen {
                if !page.take(v, h)? {
                    return Ok(page.last());
                }
            }
            next = earlier;
        }
        return Ok(next);
    }
    // A stretch at a time. `to` is the last position not looked at yet.
    let mut to = before.saturating_sub(1);
    let first = to.saturating_sub(LOOK as u64);
    while to > first && page.found.len() < page.limit {
        let start = to.saturating_sub(STEP as u64);
        let (mut seen, _) = v.events(start, (to - start) as usize)?;
        // Newest first, but what was done together in the order it was done.
        seen.sort_by_key(|h| u64::MAX - h.seq);
        for h in seen {
            if !page.take(v, h)? {
                return Ok(page.last());
            }
        }
        to = start;
    }
    Ok((to > 0).then_some(to + 1))
}
