//! What came of it when a person asked for changes, and what they have to know if nothing does: their agent stopped,
//! could not begin, or is one that works elsewhere and was not heard from (PR-5, PR-14).

use crate::home::action;
use ::inbox::home::{Need, NeedKind};
use ::pulls::comments;
use ::pulls::count;
use ::pulls::doubts;
use ::pulls::hand::{self, About, Handoff, Progress};
use ::pulls::model::{Pull, Review, State};
use ::pulls::returned::{self, CameBack};
use chat::text::excerpt;
use kernel::*;
use serde_json::json;
use std::collections::BTreeSet;

/// So many of the latest are looked at.
const MOST: usize = 200;
const WORDS: usize = 600;

/// In words, for whoever is asked to look at it again.
pub fn came(b: &CameBack) -> String {
    if b.unchanged {
        return "You are asked to look again, but nothing has changed since you asked for changes.".into();
    }
    match b.untouched.len() {
        0 if b.times >= CameBack::MANY => format!("It has changed. You asked for changes {} times so far.", b.times),
        0 => "It has changed since you asked for changes.".into(),
        1 => "It has changed, but one of your comments was not answered, and nothing changed there.".into(),
        n => format!("It has changed, but {n} of your comments were not answered, and nothing changed there."),
    }
}

/// The same for what they corrected or wanted evidence for, and whether some of that is still missing.
pub fn shown(v: &View, p: &Pull, me: &str) -> Result<Option<(String, bool)>, Fault> {
    let Some(b) = doubts::came_back(v, p)?.into_iter().find(|b| b.by.member == me) else { return Ok(None) };
    let said = match (b.wanted, b.unshown) {
        (0, _) => "It has changed since you corrected what it had assumed.".into(),
        (_, 0) => "It has changed since you asked for evidence, and there is some now.".into(),
        (1, _) => "It has changed, but still nothing shows what you asked evidence for.".into(),
        (all, n) if all == n => {
            format!("It has changed, but still nothing shows any of the {n} things you asked evidence for.")
        }
        (all, n) => format!("It has changed, but still nothing shows {n} of the {all} things you asked evidence for."),
    };
    Ok(Some((said, b.unshown > 0)))
}

/// Why nobody works on what was asked of an agent, and what it said.
fn stuck(v: &View, h: &Handoff) -> Result<(String, Option<String>), Fault> {
    if let Some(why) = &h.not_started {
        return Ok((format!("The agent could not begin on what you asked for. {why}"), None));
    }
    let Some(run) = h.run.as_ref().filter(|_| h.stopped.is_some()) else {
        return Ok(("The agent you asked has not pushed anything since.".into(), None));
    };
    let said = if v.may_know_run(run)? { crate::last_words::report(v, run, Some(&h.to))? } else { None };
    let said = said.map(|o| excerpt(o.summary.trim(), WORDS)).filter(|s| !s.is_empty());
    Ok(("The agent stopped, and there is nothing new in the change.".into(), said))
}
/// What was asked for needs no answer any more, or whoever asked is asked to look again anyway.
fn is_over(v: &View, p: &Pull, h: &Handoff) -> Result<bool, Fault> {
    Ok(match &h.about {
        // It is over once they say something else.
        About::Review(id) => {
            let all = count::reviews(v, p.id)?;
            let looks = |r: &Review| r.by.member == h.by.member && (r.answered || r.head != p.head);
            count::latest(&all).iter().find(|r| r.id == *id).is_none_or(|r| looks(r))
        }
        // It is over once they take it back, or once someone pushed something.
        About::Corrected => {
            !doubts::corrected(v, p)?.iter().any(|d| d.settled.as_ref().is_some_and(|s| s.by.member == h.by.member))
        }
        About::Comment(id) => {
            let id = id.trim_start_matches("message:");
            comments::all(v, p.id)?.iter().any(|t| t.id == id && t.resolved.is_some())
        }
        _ => false,
    })
}
/// What this person asked agents for on pull requests, and nobody works on.
pub fn needs(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    let mut known = BTreeSet::new();
    let asked = v.by::<Handoff>("by", &(me,), None, usize::MAX)?.items;
    for h in asked.into_iter().rev().filter(|h| h.is_stuck(v.now())) {
        let Some(p) = v.get::<Pull>(&h.pull)?.filter(|p| !p.state.is_finished()) else { continue };
        if is_over(v, &p, &h)? {
            continue;
        }
        if known.insert(p.id) {
            let (what, said) = stuck(v, &h)?;
            let mut n = need(v, p, &h.to, &h.about, h.stopped.unwrap_or(h.at), what, said)?;
            if !n.actions.is_empty() {
                let leave = action("pulls.take_back", json!({ "pull": h.pull, "request": h.id }));
                n.actions.insert(1, leave);
            }
            all.push(n);
        }
    }
    for (p, r) in returned::unanswered(v, me, MOST)? {
        let agent = v.get::<Member>(&p.author.member)?.is_some_and(|m| m.is_agent());
        if !agent || p.state != State::Open || v.now().saturating_sub(r.at) < hand::SILENT || known.contains(&p.id) {
            continue;
        }
        // Someone was asked to go on with it, and is not late.
        if hand::of(v, p.id)?.iter().any(|h| h.state == Progress::Asked && !h.is_stuck(v.now())) {
            continue;
        }
        if crate::last_words::at_work(v, &p)? || !known.insert(p.id) {
            continue;
        }
        let what = "Nothing has changed in the day since you asked for changes.".to_owned();
        let to = p.author.member.clone();
        all.push(need(v, p, &to, &About::Review(r.id), r.at, what, None)?);
    }
    Ok(all)
}
fn need(
    v: &View,
    p: Pull,
    to: &str,
    about: &About,
    since: u64,
    what: String,
    said: Option<String>,
) -> Result<Need, Fault> {
    let mut actions = Vec::new();
    if v.level(&p.scope())? >= Level::Write {
        let mut again = action("pulls.hand_over", json!({ "pull": p.id, "to": to, "about": about }));
        again.label = Some("Ask again".into());
        let mut close = action("pulls.close", json!({ "pull": p.id }));
        close.then = Some("Nothing of it is merged. It can be reopened while its branch is there.".into());
        actions.extend([again, close]);
    }
    Ok(Need {
        about: p.subject(),
        place: p.scope(),
        kind: NeedKind::Request,
        what,
        part_of: vec![],
        said_by: said.as_ref().map(|_| Author { member: to.to_owned(), client: None, run: None }),
        said,
        // It does nothing more until someone asks it again.
        holds_up: vec![to.to_owned()],
        work: 0,
        serves: None,
        urgent: false,
        due: None,
        since,
        actions,
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
        title: Some(p.title),
    })
}
