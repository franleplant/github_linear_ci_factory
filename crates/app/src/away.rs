//! What each area knows of the time while someone was away (NAV-13). See `inbox::away`.

use ::chat::model::{Decision, Outcome};
use ::chat::text::excerpt;
use ::find::wish::End;
use ::inbox::away::{All, Away, AwayLine, AwaySpent, FinishedTicket, GoalMoved, Reader};
use ::pulls::Pull;
use ::pulls::model::{Review, Verdict};
use kernel::*;
use objects::Source as _;
use std::collections::BTreeSet;
use tickets::model::{Category, Ticket};
use tickets::projects::{self, Initiative, Project, ProjectState};
use tickets::standing::GoalStand;
use workflows::deploy::{self, Deployment, Target};
use workflows::usage;

/// How many of each kind are looked through.
const LOOK: usize = 1000;
const TITLE: usize = 120;
/// How many finished tickets of a goal are named.
const NAMED: usize = 20;
const DAY: u64 = 24 * 60 * 60_000;
/// A change of this many lines or files is a large one.
const LARGE: (u64, usize) = (1000, 50);
/// How many changes are measured, because each is read from the repository.
const MEASURED: usize = 50;

pub fn away() -> Away {
    Away { decided, goals, alone, flags, spent }
}

fn decided(v: &View, r: &Reader, since: u64) -> Result<All, Fault> {
    // The latest first.
    let all = v.by::<Decision>("state", &(true,), None, LOOK)?;
    let open = v.by::<Decision>("state", &(false,), None, LOOK)?;
    let at_least = all.next.is_some();
    let mut lines = Vec::new();
    let mut led = None;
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
        // Whoever leads a goal answers for what is decided about its work.
        for ticket in d.about.iter().filter_map(|a| a.strip_prefix("ticket:")) {
            if concerns {
                break;
            }
            let Some(goal) = v.get::<Ticket>(&ticket.to_owned())?.and_then(|t| t.project) else { continue };
            if led.is_none() {
                led = Some(theirs(v, r)?.into_iter().map(|p| p.id).collect::<BTreeSet<_>>());
            }
            concerns = led.as_ref().is_some_and(|l| l.contains(&goal));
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

/// The goals that they lead or follow, or that belong to something larger that they do.
fn theirs(v: &View, r: &Reader) -> Result<Vec<Project>, Fault> {
    let goals = v.list::<Initiative>(&(), None, LOOK)?.items;
    let mut led = BTreeSet::new();
    for g in goals {
        if r.is_theirs(&g.owner) || r.follows(v, &format!("initiative:{}", g.id), &g.scope())? {
            led.insert(g.id);
        }
    }
    let mut all = Vec::new();
    for p in v.list::<Project>(&(), None, LOOK)?.items {
        if p.lead.as_ref().is_some_and(|l| r.is_theirs(l))
            || p.initiative.as_ref().is_some_and(|i| led.contains(i))
            || r.follows(v, &format!("project:{}", p.id), &p.scope())?
        {
            all.push(p);
        }
    }
    Ok(all)
}

fn goals(v: &View, r: &Reader, since: u64) -> Result<Vec<GoalMoved>, Fault> {
    let mut all = Vec::new();
    for p in theirs(v, r)? {
        let about = format!("project:{}", p.id);
        let stuck = p.state != ProjectState::Paused && !p.state.over();
        let now = projects::movement(v, &p)?;
        let stuck = stuck && now.stand == GoalStand::Stuck && now.after.is_empty();
        let mut g = GoalMoved { about, title: p.name, done: 0, added: 0, open: 0, stuck, finished: Vec::new() };
        for t in v.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items {
            g.added += u64::from(t.created_at > since);
            g.open += u64::from(!t.category.is_closed());
            if let Some(at) = t.closed_at.filter(|at| t.category == Category::Done && *at > since) {
                g.done += 1;
                g.finished.push(FinishedTicket { about: format!("ticket:{}", t.id), title: t.title, at });
            }
        }
        g.finished.sort_by(|a, b| (b.at, &a.about).cmp(&(a.at, &b.about)));
        g.finished.truncate(NAMED);
        if g.stuck || g.done + g.added > 0 || p.ended_at.is_some_and(|at| at > since) {
            all.push(g);
        }
    }
    Ok(all)
}

fn is_person(v: &View, member: &str) -> Result<bool, Fault> {
    Ok(v.get::<Member>(&member.to_owned())?.is_some_and(|m| !m.is_agent()))
}

/// Why a change that merged by itself deserves a look, the most important first. With what is said
/// about it.
fn worth_a_look(v: &View, p: &Pull, measure: bool) -> Result<(u8, &'static str), Fault> {
    let wish = ::find::wish::of(v, &p.subject())?;
    if wish.is_some_and(|w| w.end == End::Agent && !w.cut) {
        return Ok((0, "Nobody asked for this."));
    }
    if ::evidence::position::of(v, &p.subject())?.is_some_and(|e| e.claims + e.claims_not_shown == 0) {
        return Ok((1, "It makes no claims about what it does."));
    }
    if let (true, Some(l)) = (measure, &p.landed) {
        let s = ::pulls::change::repo(v, &p.repo)?.reader(v)?;
        let tree = |c| Ok::<_, Fault>(s.commit(c).map_err(::code::packs::fault)?.tree);
        let all = ::code::ops::browse::changes(&s, Some(tree(l.before)?), tree(l.commit)?)?;
        let lines = |f: &::code::ops::browse::FileChange| {
            u64::from(f.lines_added.unwrap_or(0)) + u64::from(f.lines_removed.unwrap_or(0))
        };
        if all.total >= LARGE.1 || all.files.iter().map(lines).sum::<u64>() >= LARGE.0 {
            return Ok((2, "It is a large change."));
        }
    }
    Ok((3, "It merged."))
}

/// Changes where no person wrote, approved, asked for or did the merge, and deployments that no person
/// asked for or approved. Those that deserve a look come first, or else they get lost among the rest.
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
        let (rank, what) = worth_a_look(v, &p, lines.len() < MEASURED)?;
        let line = AwayLine {
            about: p.subject(),
            what: what.into(),
            answer: None,
            by: Some(p.author.clone()),
            at: landed.at,
            title: p.title,
        };
        lines.push((rank, line));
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
            let line = AwayLine {
                about,
                title: format!("{} to {}", d.name, d.target),
                what: "It was deployed.".into(),
                answer: None,
                by: Some(d.asked_by).filter(|a| !a.member.is_empty()),
                at,
            };
            lines.push((3, line));
        }
    }
    lines.sort_by(|(r, a), (q, b)| (r, b.at, &a.about).cmp(&(q, a.at, &b.about)));
    Ok(All { lines: lines.into_iter().map(|l| l.1).collect(), at_least })
}

fn flags(v: &View, _: &Reader, since: u64) -> Result<All, Fault> {
    let mut lines = Vec::new();
    let mut at_least = false;
    for decided in [false, true] {
        let all = <agents::flags::List as Query>::run(v, agents::flags::FlagsIn { run: None, agent: None, decided })?;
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
                title: f.title,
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
