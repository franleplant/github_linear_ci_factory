//! What lies around after agents worked for a while: changes whose ticket was given up or done without them, that
//! build on one that was closed, that another one did already, or that nobody asked for and nobody looks at (NAV-15).
//! None of them is offered for merging like any other. Whoever answers for the agent says what is to become of it.

use crate::home::action;
use ::find::wish::{self, Trouble, Wanted};
use ::inbox::home::{AskedAlike, Need, NeedKind};
use ::pulls::life;
use ::pulls::model::{Pull, State};
use ::pulls::others::LeftOver;
use ::pulls::stack;
use kernel::*;
use serde_json::json;
use std::collections::BTreeSet;
use tickets::model::{Category, Ticket};

/// So many of one agent are looked at, and so many of the latest closed ones of a repository.
const MOST: usize = 200;
/// Nobody asked for it, and nothing happened in it for so long.
const QUIET: u64 = 14 * 24 * 3_600_000;

/// Why, and since when.
struct Found {
    why: LeftOver,
    since: u64,
}

/// Why nobody may want this change any more, as far as whoever looks can see that. Nothing for what people made.
pub fn of(v: &View, p: &Pull) -> Result<Option<LeftOver>, Fault> {
    Ok(found(v, p)?.map(|f| f.why))
}
fn found(v: &View, p: &Pull) -> Result<Option<Found>, Fault> {
    let is_open = matches!(p.state, State::Draft | State::Open);
    if !is_open || !v.get::<Member>(&p.author.member)?.is_some_and(|m| m.is_agent()) {
        return Ok(None);
    }
    // What came after a person said that they want it counts again.
    let wanted = v.get::<Wanted>(&p.subject())?.map_or(0, |w| w.at);
    let mut why = match tickets_over(v, p, wanted)? {
        Some(f) => f,
        None => match below(v, p, wanted)? {
            Some(f) => f,
            None => match done_by_another(v, p, wanted)? {
                Some(f) => f,
                None => match unasked(v, p)? {
                    Some(f) => f,
                    None => return Ok(None),
                },
            },
        },
    };
    // Somebody may still need it.
    let mut needed: BTreeSet<u64> =
        stack::above(v, p)?.iter().filter(|a| !a.state.is_finished()).map(|a| a.id).collect();
    let open = v.by::<Pull>("repo", &(&p.repo, false), None, MOST)?.items;
    needed.extend(open.iter().filter(|a| a.after.contains(&p.id)).map(|a| a.id));
    if let Some(first) = needed.first() {
        why.why.certain = false;
        why.why.what += &match needed.len() {
            1 => format!(" Pull request {first} builds on it."),
            n => format!(" {n} other pull requests build on it, such as {first}."),
        };
    }
    Ok(Some(why))
}
fn because(what: impl Into<String>, certain: bool, since: u64) -> Option<Found> {
    Some(Found { why: LeftOver { what: what.into(), certain, into: None }, since })
}

/// What it is for was closed. A ticket that whoever looks cannot see may still be open.
fn tickets_over(v: &View, p: &Pull, wanted: u64) -> Result<Option<Found>, Fault> {
    let mut all: Vec<Ticket> = Vec::new();
    for id in &p.closes {
        let over = |t: &Ticket| t.category.is_closed() && t.closed_at.is_some_and(|at| at > wanted);
        let Some(t) = v.get::<Ticket>(id)?.filter(over) else { continue };
        // Whoever finished it knows of their own change, and is about to merge it.
        if t.category == Category::Done && closed_by(v, &t)?.as_ref() == Some(&p.author.member) {
            return Ok(None);
        }
        all.push(t);
    }
    let Some(since) = all.iter().filter_map(|t| t.closed_at).max() else { return Ok(None) };
    let every = |c: Category| all.iter().all(|t| t.category == c);
    let one = all.len() == 1;
    Ok(match () {
        // What is done of several needs no word. What was given up is still in it.
        () if all.len() < p.closes.len() => {
            let given_up = all.iter().any(|t| t.category == Category::Cancelled);
            because("One of its tickets was cancelled, and another is still open.", false, since).filter(|_| given_up)
        }
        () if every(Category::Cancelled) => {
            because(if one { "Its ticket was cancelled." } else { "All of its tickets were cancelled." }, true, since)
        }
        () if one && every(Category::Duplicate) => because("Its ticket was closed as a duplicate.", false, since),
        () if one => because("Its ticket was finished without it.", false, since),
        () => because("All of its tickets were closed without it.", false, since),
    })
}
fn closed_by(v: &View, t: &Ticket) -> Result<Option<String>, Fault> {
    let all = v.history(&t.subject(), None, MOST)?;
    Ok(all.into_iter().find(|h| h.event.kind == "ticket.closed").map(|h| h.actor.member))
}

/// What it was built on was closed without merging, so it would merge into a branch that leads nowhere.
fn below(v: &View, p: &Pull, wanted: u64) -> Result<Option<Found>, Fault> {
    if ::pulls::ready::below(v, p)?.is_some() {
        return Ok(None);
    }
    let all = v.by::<Pull>("repo", &(&p.repo, true), None, MOST)?.items;
    let on = |b: &&Pull| b.from.repo == p.repo && b.from.branch == p.into && b.id != p.id;
    let Some(b) = all.iter().filter(on).max_by_key(|b| b.closed_at) else { return Ok(None) };
    let at = b.closed_at.unwrap_or_default();
    // A branch that lives on, such as one for a release, can have had such a one long before.
    if b.state != State::Closed || at < p.created_at || at <= wanted {
        return Ok(None);
    }
    let what = format!("It builds on pull request {}, which was closed without merging.", b.id);
    Ok(Some(Found { why: LeftOver { what, certain: false, into: Some(b.into.clone()) }, since: at }))
}

/// Somebody else's change for the same ticket has merged since.
fn done_by_another(v: &View, p: &Pull, wanted: u64) -> Result<Option<Found>, Fault> {
    for t in &p.closes {
        if v.get::<Ticket>(t)?.is_none() {
            continue;
        }
        for c in tickets::links::closers(v, t)? {
            let Ok(id) = c.id.parse::<u64>() else { continue };
            let Some(o) = v.get::<Pull>(&id)?.filter(|o| o.state == State::Merged) else { continue };
            let at = o.closed_at.unwrap_or_default();
            if o.author.member != p.author.member && at > p.created_at && at > wanted {
                return Ok(because(
                    format!("Pull request {id}, by someone else, merged for the same ticket."),
                    false,
                    at,
                ));
            }
        }
    }
    Ok(None)
}

fn unasked(v: &View, p: &Pull) -> Result<Option<Found>, Fault> {
    if v.now().saturating_sub(p.updated_at) < QUIET {
        return Ok(None);
    }
    let nobody = wish::of(v, &p.subject())?.is_some_and(|w| w.trouble == Some(Trouble::Unasked));
    Ok(because("Nobody asked for this, and nothing has happened in it for two weeks.", false, p.updated_at)
        .filter(|_| nobody))
}

/// What is left over of the agents that these people answer for. With several, they are gone through together.
pub fn needs(v: &View, me: &str, teams: &[String]) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    for (kind, id) in [("member", me)].into_iter().chain(teams.iter().map(|t| ("team", t.as_str()))) {
        for agent in v.by::<Member>("sponsor", &(kind, id), None, usize::MAX)?.items {
            for p in v.by::<Pull>("author", &(&agent.id, false), None, MOST)?.items {
                if v.level(&p.scope())? < Level::Write || crate::home::is_stopped(v, &p)? {
                    continue;
                }
                all.extend(found(v, &p)?.map(|f| (f.why.certain, need(p, f))));
            }
        }
    }
    all.sort_by_key(|(certain, n)| (!certain, n.since));
    Ok(all.into_iter().map(|(_, n)| n).collect())
}
fn need(p: Pull, f: Found) -> Need {
    let mut close = action("pulls.close", json!({ "pull": p.id }));
    close.label = Some("Close it".into());
    close.then = Some("Nothing of it is merged. It can be reopened while its branch is there.".into());
    close.recommended = f.why.certain;
    let mut keep = action("wish.want", json!({ "of": p.subject() }));
    keep.label = Some("Keep it".into());
    keep.then = Some("It waits to be merged like any other.".into());
    let mut actions = vec![close];
    match f.why.into {
        Some(into) => {
            let mut go_on = action("pulls.edit", json!({ "pull": p.id, "into": into }));
            go_on.label = Some(format!("Have it go into {into}"));
            go_on.then = Some("What it was built on is still in it, and would merge with it.".into());
            actions.push(go_on);
        }
        None => actions.push(keep),
    }
    Need {
        about: p.subject(),
        place: p.scope(),
        kind: NeedKind::Request,
        what: f.why.what,
        part_of: p.closes.iter().map(|t| format!("ticket:{t}")).collect(),
        said: None,
        said_by: None,
        holds_up: vec![],
        work: 0,
        serves: None,
        urgent: false,
        due: None,
        since: f.since,
        actions,
        own_words: false,
        same: vec![],
        others: vec![],
        alike: Some(AskedAlike { key: "left_over".into(), workflow: None, tickets: false }),
        handed_in: None,
        title: Some(p.title),
    }
}

/// A ticket was closed. What an agent elsewhere asked about it needs no answer any more, and a change for it must not
/// merge by itself if the ticket was given up.
pub fn on_closed(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let id = e.data["ticket"].as_str().unwrap_or_default().to_owned();
    let by = tx.actor().member.clone();
    tx.as_system("whoever asked or works on it may be elsewhere", |tx| {
        let mut changes = Vec::new();
        for c in tickets::links::closers(tx, &id)? {
            let Ok(id) = c.id.parse::<u64>() else { continue };
            changes.extend(tx.get::<Pull>(&id)?);
        }
        // Merging says nothing about what is still asked. The answer may change what was merged.
        if !changes.iter().any(|p| p.state == State::Merged) {
            chat::decisions::withdraw_about(tx, &format!("ticket:{id}"), &by)?;
        }
        if e.data["category"] != "cancelled" {
            return Ok(());
        }
        for p in changes {
            let is_open = matches!(p.state, State::Draft | State::Open | State::Queued) && p.author.member != by;
            if is_open && tickets_over(tx, &p, 0)?.is_some_and(|f| f.why.certain) {
                life::hold_back(tx, p.id, "Its ticket was cancelled.")?;
            }
        }
        Ok(())
    })
}
