//! Old closed tickets are read as a short account of them (TKT-17). Nothing is thrown away.

use crate::flow::Flow;
use crate::life::mine;
use crate::model::*;
use crate::operation;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const DAY: u64 = 86_400_000;

/// Closed now, so it will be summarized once it is old enough.
pub fn closed(tx: &mut Tx, t: &Ticket) -> Result<(), Fault> {
    match Flow::of(tx, &t.team)?.compact_days {
        Some(days) => due(tx, &t.team, tx.now() + u64::from(days) * DAY),
        None => Ok(()),
    }
}
/// Looks through the team's old tickets at this time.
pub fn due(tx: &mut Tx, team: &str, at: u64) -> Result<(), Fault> {
    tx.at("tickets.compact", &Scope::team(team), json!({ "team": team }), at).map(|_| ())
}

/// Rings when a closed ticket of a team may have become old enough.
pub fn ring(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    const AT_ONCE: usize = 100;
    let team = payload["team"].as_str().unwrap_or_default().to_owned();
    let Some(days) = Flow::of(tx, &team)?.compact_days else { return Ok(()) };
    let now = tx.now();
    let old = |t: &Ticket| t.closed_at.is_some_and(|c| c + u64::from(days) * DAY <= now);
    let next = tx.by::<Ticket>("whole", &(&team,), None, AT_ONCE)?.items;
    let more = next.len() == AT_ONCE;
    let mut done = 0;
    for mut t in next.into_iter().filter(old) {
        t.summary = Some(account(tx, &t)?);
        // Made from its text and its notes, so it is trusted no more than the text was.
        t.origin = tx.origin(&t.scope(), &t.content(), Some(&t.origin))?;
        tx.put(&t)?;
        tx.emit(&t.scope(), &t.subject(), &said::Summarized { ticket: t.id.clone() })?;
        done += 1;
    }
    if more && done == AT_ONCE { due(tx, &team, tx.now()) } else { Ok(()) }
}

/// What someone who finds the ticket later wants to know: how it ended and what was learned.
fn account(v: &View, t: &Ticket) -> Result<String, Fault> {
    let short = |s: &str| {
        let mut out: String = s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect();
        if s.chars().count() > 400 {
            out.push_str(" (shortened)");
        }
        out
    };
    let mut lines = Vec::new();
    let end = match t.category {
        Category::Done => "Done",
        Category::Cancelled => "Cancelled",
        _ => "Closed as a duplicate",
    };
    lines.push(match (&t.reason, &t.duplicate_of) {
        (Some(why), _) => format!("{end}: {}", short(why)),
        (None, Some(other)) => format!("{end} of ticket:{other}."),
        _ => format!("{end}."),
    });
    let supported = t.criteria.iter().filter(|c| c.supported).count();
    if !t.criteria.is_empty() {
        lines.push(format!("{supported} of {} acceptance criteria were supported by evidence.", t.criteria.len()));
    }
    let merged: Vec<String> = v
        .by::<Pull>("closes", &(&t.id,), None, 20)?
        .items
        .into_iter()
        .filter(|p| p.state == PullState::Merged)
        .map(|p| format!("pull:{}", p.id))
        .collect();
    if !merged.is_empty() {
        lines.push(format!("Merged in {}.", merged.join(", ")));
    }
    if let Some(n) = v.list::<Note>(&(&t.id,), None, 1)?.items.pop() {
        for (name, part) in [("Learned", &n.findings), ("Left to do", &n.next)] {
            if !part.trim().is_empty() {
                lines.push(format!("{name}: {}", short(part)));
            }
        }
    }
    Ok(lines.join("\n"))
}

operation!(Summarize: SummarizeIn => Ticket, "tickets.summarize", "Summarize ticket", "Writes a better summary of a closed ticket than the one made by itself. Readers get it instead of the full text, which stays available.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SummarizeIn {
    pub ticket: String,
    pub summary: String,
}
impl Command for Summarize {
    fn run(tx: &mut Tx, i: SummarizeIn) -> Result<Ticket, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        if !t.category.is_closed() {
            return Err(Fault::conflict(
                "Only closed tickets are summarized. Write a note about where this one stands.",
            ));
        }
        let text = i.summary.trim();
        if text.is_empty() || text.len() > 4000 {
            return Err(Fault::invalid("A summary has 1 to 4,000 bytes."));
        }
        t.summary = Some(text.into());
        t.origin = tx.origin(&t.scope(), &t.content(), Some(&t.origin))?;
        tx.put(&t)?;
        tx.emit(&t.scope(), &t.subject(), &said::Summarized { ticket: t.id.clone() })?;
        Ok(t)
    }
}
