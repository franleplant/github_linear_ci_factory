use crate::model::*;
use kernel::log::{LogRecord, is_intact};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How many records are read for one page, so that a rare filter still answers quickly.
const READ: u64 = 2000;

/// The oldest record of the page that ends before `end`. Always at a multiple of `READ`, so that the
/// pages behind the newest stay what they are while the log grows, and nobody has to read them again.
/// The newest goes one further back, because it would often be nearly empty otherwise.
fn oldest(end: u64, newest: bool) -> u64 {
    ((end - 1) / READ).saturating_sub(u64::from(newest)) * READ
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AuditIn {
    /// A person or agent who did it, or for whom it was done.
    #[serde(default)]
    pub member: Option<String>,
    /// What it was done to, such as `team:core` or `member:k3f9`.
    #[serde(default)]
    pub object: Option<String>,
    /// The start of the event's name, such as `access.` or `token.revoked`.
    #[serde(default)]
    pub event: Option<String>,
    /// Milliseconds since 1970. From this time on.
    #[serde(default)]
    pub since: Option<u64>,
    /// Milliseconds since 1970. Before this time.
    #[serde(default)]
    pub until: Option<u64>,
    /// Include ordinary work as well, where you can see it.
    #[serde(default)]
    pub everything: bool,
    /// The `next` value of the page before.
    #[serde(default)]
    pub before: Option<u64>,
    /// 100 if left out, 1,000 at most.
    #[serde(default)]
    pub limit: Option<usize>,
}
/// One command, with what it did.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AuditEntry {
    /// Its position in the organization's log.
    pub seq: u64,
    /// Milliseconds since 1970.
    pub at: u64,
    pub operation: String,
    pub by: Author,
    /// `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`.
    pub route: String,
    pub events: Vec<Event>,
    /// Other events of the same command are in places you cannot see.
    pub hidden: usize,
    /// Covers this record and, through `previous`, all before it.
    pub hash: String,
    pub previous: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AuditPage {
    /// Newest first.
    pub entries: Vec<AuditEntry>,
    /// Pass as `before` to continue. There can be more even when this page has few or none.
    pub next: Option<u64>,
    /// Every record read for this page is unaltered and follows the one before it.
    pub intact: bool,
}
operation!(Audit: AuditIn => AuditPage, "access.audit", "Audit log", "Who changed access, policy, secrets and members, when and through which route, newest first. For administrators. Follow `next` to export all of it.");
impl Query for Audit {
    fn run(view: &View, i: AuditIn) -> Result<AuditPage, Fault> {
        view.require(&Scope::org(), Level::Manage)?;
        let limit = i.limit.unwrap_or(100).clamp(1, 1000);
        let end = i.before.unwrap_or(u64::MAX).clamp(1, view.position()? + 1);
        // One more than is shown, so that each page is checked against the next.
        let start = oldest(end, i.before.is_none()).saturating_sub(2);
        let records = view.log(start, usize::try_from(end - 1 - start).unwrap_or(0))?;
        let intact = is_intact(&records) && (start > 0 || records.first().is_none_or(|r| r.previous.is_empty()));
        let skip = usize::from(start > 0);
        let mut entries = Vec::new();
        for r in records.into_iter().skip(skip).rev() {
            if i.since.is_some_and(|s| r.at < s) {
                return Ok(AuditPage { entries, next: None, intact });
            }
            let seq = r.seq;
            if let Some(e) = entry(view, &i, r)? {
                entries.push(e);
            }
            if entries.len() == limit && seq > 1 {
                return Ok(AuditPage { entries, next: Some(seq), intact });
            }
        }
        Ok(AuditPage { entries, next: (start > 0).then_some(start + 2), intact })
    }
}

fn entry(view: &View, i: &AuditIn, r: LogRecord) -> Result<Option<AuditEntry>, Fault> {
    if i.until.is_some_and(|u| r.at >= u) {
        return Ok(None);
    }
    let of_member = |m: &String| {
        r.actor.member == *m
            || r.actor.asked_by.as_ref() == Some(m)
            || r.events.iter().any(|e| e.audited && e.subject == subject(m))
    };
    if i.member.as_ref().is_some_and(|m| !of_member(m)) {
        return Ok(None);
    }
    let by = r.actor.author();
    let mut events = Vec::new();
    let mut hidden = 0;
    for e in r.events {
        if !e.audited && view.level(&e.scope)? < Level::Read {
            hidden += 1;
        } else if (e.audited || i.everything)
            && i.object.as_ref().is_none_or(|o| e.subject == *o)
            && i.event.as_ref().is_none_or(|k| e.kind.starts_with(k.as_str()))
        {
            events.push(e);
        }
    }
    Ok((!events.is_empty()).then_some(AuditEntry {
        seq: r.seq,
        at: r.at,
        operation: r.op,
        by,
        route: r.actor.route,
        events,
        hidden,
        hash: r.hash,
        previous: r.previous,
    }))
}
