//! What each area knows of the time while someone was away (NAV-13). See `inbox::away`.

use ::chat::model::{Decision, Outcome};
use ::chat::text::excerpt;
use ::inbox::away::{All, Away, AwayLine, AwaySpent, GoalMoved, Reader};
use ::pulls::Pull;
use ::pulls::model::{Review, Verdict};
use kernel::*;
use std::collections::BTreeSet;
use tickets::model::Ticket;
use tickets::projects::{Initiative, Project};
use workflows::deploy::{self, Deployment, Target};
use workflows::usage;

/// How many of each kind are looked through.
const LOOK: usize = 1000;
const TITLE: usize = 120;
const DAY: u64 = 24 * 60 * 60_000;

pub fn away() -> Away {
    Away { decided, goals, alone, flags, spent }
}

fn decided(v: &View, r: &Reader, since: u64) -> Result<All, Fault> {
    // The latest first.
    let all = v.by::<Decision>("state", &(true,), None, LOOK)?;
    let open = v.by::<Decision>("state", &(false,), None, LOOK)?;
    let at_least = all.next.is_some();
    let mut lines = Vec::new();
    // One whose time ran out counts as over at once, and may still be filed as open.
    for d in all.items.into_iter().chain(open.items).map(|d| d.at(v.now())) {
        let at = d.closed_at.unwrap_or(0);
        // A standing answer of theirs was given without them all the same (NAV-14).
        let standing = d.settled.as_ref().map(|s| s.set_by.clone());
        let mine = standing.is_none() && d.closed_by.as_ref().is_some_and(|c| c.member == r.me);
        if at <= since || mine || !matches!(d.state, Outcome::Answered | Outcome::Expired) {
            continue;
        }
        let me = r.me.to_owned();
        let mut concerns = d.ask.contains(&me) || d.told.contains(&me) || r.is_theirs(&d.asked_by.member);
        concerns = concerns || standing.as_ref().is_some_and(|s| s == r.me);
        for about in &d.about {
            concerns = concerns || r.follows(v, about, &d.place)?;
        }
        if !concerns {
            continue;
        }
        let what = match (d.state, d.chosen) {
            _ if standing.is_some() => "A standing answer settled this, so nobody was asked.",
            (Outcome::Answered, _) => "Someone else decided this.",
            (_, Some(_)) => "Nobody answered in time, so the default that was announced counts.",
            _ => "Nobody answered in time, and nothing was decided.",
        };
        lines.push(AwayLine {
            about: d.subject(),
            title: excerpt(&d.question, TITLE),
            what: what.into(),
            answer: d.chosen.and_then(|c| d.options.get(c)).map(|o| o.label.clone()),
            by: standing.map(|member| Author { member, client: None, run: None }).or(d.closed_by),
            at,
        });
    }
    lines.sort_by(|a, b| (b.at, &a.about).cmp(&(a.at, &b.about)));
    Ok(All { lines, at_least })
}

fn goals(v: &View, r: &Reader, since: u64) -> Result<Vec<GoalMoved>, Fault> {
    let goals = v.list::<Initiative>(&(), None, LOOK)?.items;
    let mut led = BTreeSet::new();
    for g in goals {
        if r.is_theirs(&g.owner) || r.follows(v, &format!("initiative:{}", g.id), &g.scope())? {
            led.insert(g.id);
        }
    }
    let mut all = Vec::new();
    for p in v.list::<Project>(&(), None, LOOK)?.items {
        let about = format!("project:{}", p.id);
        let theirs = p.lead.as_ref().is_some_and(|l| r.is_theirs(l))
            || p.initiative.as_ref().is_some_and(|i| led.contains(i))
            || r.follows(v, &about, &p.scope())?;
        if !theirs {
            continue;
        }
        let mut g = GoalMoved { about, title: p.name, done: 0, added: 0, open: 0 };
        for t in v.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items {
            g.done +=
                u64::from(t.category == tickets::model::Category::Done && t.closed_at.is_some_and(|at| at > since));
            g.added += u64::from(t.created_at > since);
            g.open += u64::from(!t.category.is_closed());
        }
        if g.done + g.added > 0 || p.ended_at.is_some_and(|at| at > since) {
            all.push(g);
        }
    }
    Ok(all)
}

fn is_person(v: &View, member: &str) -> Result<bool, Fault> {
    Ok(v.get::<Member>(&member.to_owned())?.is_some_and(|m| !m.is_agent()))
}

/// Changes where no person wrote, approved, asked for or did the merge, and deployments that no person
/// asked for or approved.
fn alone(v: &View, r: &Reader, since: u64) -> Result<All, Fault> {
    let pulls = v.by::<Pull>("merged", &(), None, LOOK)?;
    let mut at_least = pulls.next.is_some();
    let mut lines = Vec::new();
    for p in pulls.items {
        let Some(landed) = p.landed.as_ref().filter(|l| l.at > since) else {
            at_least = false;
            break;
        };
        let by_policy = p.auto.as_ref().is_some_and(|a| a.under.is_some());
        if is_person(v, &p.author.member)? || !by_policy && is_person(v, &landed.by.member)? {
            continue;
        }
        let mut approved = false;
        for review in v.list::<Review>(&(p.id,), None, usize::MAX)?.items {
            approved |= review.verdict == Verdict::Approve && is_person(v, &review.by.member)?;
        }
        if approved || !(r.is_theirs(&p.author.member) || r.follows(v, &p.subject(), &p.scope())?) {
            continue;
        }
        lines.push(AwayLine {
            about: p.subject(),
            what: "It merged with no person involved.".into(),
            answer: None,
            by: Some(p.author.clone()),
            at: landed.at,
            title: p.title,
        });
    }
    for t in v.list::<Target>(&(), None, usize::MAX)?.items {
        for d in v.by::<Deployment>("target", &(&t.place.0, &t.name), None, 100)?.items {
            let Some(at) = d.live_at.filter(|at| *at > since) else { continue };
            let mut person = is_person(v, &d.asked_by.member)?;
            for a in d.approvals.iter().filter(|a| a.approved) {
                person = person || is_person(v, &a.by.member)?;
            }
            let about = deploy::subject(&d.id);
            // Whoever manages a place answers for what runs there.
            if person || !(v.level(&t.place)? >= Level::Manage || r.follows(v, &about, &t.place)?) {
                continue;
            }
            lines.push(AwayLine {
                about,
                title: format!("{} to {}", d.name, d.target),
                what: "It was deployed with no person involved.".into(),
                answer: None,
                by: Some(d.asked_by).filter(|a| !a.member.is_empty()),
                at,
            });
        }
    }
    lines.sort_by(|a, b| (b.at, &a.about).cmp(&(a.at, &b.about)));
    Ok(All { lines, at_least })
}

fn flags(v: &View, _: &Reader, since: u64) -> Result<All, Fault> {
    let mut lines = Vec::new();
    let mut at_least = false;
    for decided in [false, true] {
        let all = <agents::flags::List as Query>::run(v, agents::flags::FlagsIn { run: None, decided })?;
        at_least |= all.cut;
        for f in all.items {
            let last = f.flag.decisions.last();
            let at = last.map_or(f.flag.at, |d| d.at);
            // One that is still open counts however old it is.
            if last.is_some() && at <= since {
                continue;
            }
            lines.push(AwayLine {
                about: format!("flag:{}", f.flag.id),
                title: f.flag.kind.title().into(),
                what: match last {
                    None => "Nobody has looked at this yet.",
                    Some(d) if d.harmless => "Someone looked, and nothing was wrong.",
                    Some(_) => "Someone looked, and it was a problem.",
                }
                .into(),
                answer: None,
                by: last.map(|d| d.by.clone()),
                at,
            });
        }
    }
    Ok(All { lines, at_least })
}

fn spent(v: &View, since: u64) -> Result<AwaySpent, Fault> {
    let days = v.now() / DAY - since / DAY + 1;
    let input = usage::UsageIn { place: None, workflow: None, days: Some(days) };
    let all = <usage::Get as Query>::run(v, input)?.all;
    Ok(AwaySpent { cost: all.cost, runs: all.runs, since: since / DAY * DAY })
}
