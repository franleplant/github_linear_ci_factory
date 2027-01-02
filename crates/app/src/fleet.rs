//! What each area knows of an agent, for the list of all of them (FAC-36). An area where agents
//! work adds it here. See `fleet::Areas`.

use crate::home;
use ::access::model::Profile;
use ::chat::decisions;
use ::chat::model::{Decision, Message, Outcome};
use ::chat::text::excerpt;
use ::fleet::retire::{Left, LeftHow};
use ::fleet::{Areas, Became, Did, Known, Last, PERIOD, Record, Waits, Work};
use ::pulls::{Pull, State};
use agents::flags::{self, FlagsIn};
use agents::ops::Agent;
use agents::quality::{QualityIn, Results};
use agents::work::{How, Outcome as Said, Session};
use kernel::access::Grant;
use kernel::*;
use std::collections::BTreeSet;
use tickets::model::{Category, Moved, Note, Ticket};
use workflows::engine;
use workflows::model::{Run, RunState, StepRun, StepState, Workflow};

/// How many of each kind are looked at.
const MOST: usize = 200;
/// How many of the latest tasks of an agent are looked at for what goes on.
const TASKS: usize = 20;
/// How much of a question is shown.
const BEGINNING: usize = 200;

pub fn areas() -> Areas {
    Areas { known, lately, waits, open, stopped, hand_over }
}

fn known(v: &View, m: &Member, from: u64) -> Result<Known, Fault> {
    let agent = v.get::<Agent>(&m.id)?;
    let mut last: Vec<Last> = Vec::new();
    let (held, covered) = home::held(v, &m.id)?;
    // Where its pull request waits for someone, its ticket does too, as on the overview.
    let waits = held.iter().any(|w| w.about.starts_with("pull:") && w.rests)
        && !held.iter().any(|w| w.about.starts_with("pull:") && !w.rests);
    for t in held.iter().filter_map(|w| w.about.strip_prefix("ticket:")) {
        // Taking it, moving it, and saying where it stands.
        let moved = v.list::<Moved>(&(t,), None, usize::MAX)?.items.into_iter().filter(|x| x.by == m.id).map(|x| x.at);
        let noted = v.list::<Note>(&(t,), None, MOST)?.items.into_iter().filter(|n| n.author.member == m.id);
        let at = moved.chain(noted.map(|n| n.at)).max();
        last.extend(at.map(|at| Last { at, about: format!("ticket:{t}") }));
    }
    let asked = questions(v, &m.id)?;
    let mut work: Vec<Work> = held
        .into_iter()
        // A ticket that it holds goes on. Its pull request waits for someone, or for a change that
        // it would make as part of a ticket or a task.
        .map(|w| Work {
            // Nor does one that it asked about, or that it was not heard from for hours.
            goes_on: w.about.starts_with("ticket:")
                && !w.stuck
                && w.what != home::PAUSED
                && w.what != home::HANDED_IN
                && w.quiet_since.is_none()
                && !(waits && covered.contains(&w.about))
                && !asked.iter().any(|(_, about)| about.contains(&w.about)),
            silent: w.quiet_since.is_some(),
            held: w.needs.is_some() || w.what == home::PAUSED,
            about: w.about,
            title: w.title,
            what: w.what,
            since: w.since,
        })
        .collect();
    work.extend(tasks(v, &m.id, &mut last)?);
    work.extend(asked.into_iter().map(|(w, _)| w));

    let mut record = Record::default();
    for p in v.by::<Pull>("author", &(&m.id, true), None, MOST)?.items {
        let ended = p.landed.as_ref().map(|l| l.at).or(p.closed_at).unwrap_or(p.updated_at);
        last.push(Last { at: p.created_at, about: p.subject() });
        if ended < from {
            continue;
        }
        match became(v, &p)? {
            Became::Reverted => record.reverted += 1,
            Became::Merged => record.merged += 1,
            _ => record.abandoned += 1,
        }
    }
    for t in v.by::<Ticket>("assignee", &(&m.id, true), None, MOST)?.items {
        last.extend(t.closed_at.map(|at| Last { at, about: format!("ticket:{}", t.id) }));
        record.tickets += u64::from(t.category == Category::Done && t.closed_at.is_some_and(|at| at >= from));
    }
    if let Some(m) = v.by::<Message>("by", &(&m.id,), None, 1)?.items.pop() {
        last.push(Last { at: m.at, about: format!("message:{}", m.id) });
    }
    let cost = match &agent {
        Some(a) => {
            let weeks = Some(PERIOD / (7 * 24 * 3_600_000));
            Some(Results::run(v, QualityIn { workflow: None, agent: Some(a.id.clone()), weeks })?.total.cost)
        }
        None => None,
    };
    let given = v.as_system("only used to tell whether two agents are for the same places", |v| {
        v.by::<Grant>("subject", &("member", &m.id), None, usize::MAX)
    })?;
    // One that works elsewhere has no definition, but whoever answers for it can say what it is for.
    let mut about = agent.as_ref().map(|a| a.definition.about.clone()).unwrap_or_default();
    if about.trim().is_empty() {
        about = v.get::<Profile>(&m.id)?.map(|p| p.about).unwrap_or_default();
    }
    Ok(Known {
        purpose: Some(about).filter(|a| !a.trim().is_empty()),
        places: given.items.into_iter().map(|g| g.scope.0).collect(),
        instructions: agent.map(|a| a.definition.instructions),
        work,
        last: last.into_iter().max_by_key(|l| l.at),
        cost,
        record,
    })
}

fn became(v: &View, p: &Pull) -> Result<Became, Fault> {
    let taken_back =
        || Ok::<_, Fault>(v.by::<Pull>("reverts", &(p.id,), None, MOST)?.items.iter().any(|r| r.landed.is_some()));
    Ok(match p.state {
        s if !s.is_finished() => Became::Open,
        State::Merged if taken_back()? => Became::Reverted,
        State::Merged => Became::Merged,
        _ => Became::Dropped,
    })
}

/// What someone who opens the page of an agent wants to know first. A ticket that one of its pull
/// requests closes is not listed beside that.
fn lately(v: &View, m: &Member, from: u64) -> Result<Vec<Did>, Fault> {
    let mut all = Vec::new();
    let mut by_pull = BTreeSet::new();
    for over in [false, true] {
        for p in v.by::<Pull>("author", &(&m.id, over), None, MOST)?.items {
            by_pull.extend(p.closes.iter().filter(|_| p.links_count).cloned());
            let at = p.landed.as_ref().map(|l| l.at).or(p.closed_at).unwrap_or(p.created_at);
            let became = became(v, &p)?;
            let brought = became == Became::Merged && tickets::cause::brought_a_fault(v, p.id)?;
            let backs = if became == Became::Merged { crate::causes::reverts(v, p.id)? } else { vec![] };
            let undone_in = backs.iter().find(|r| !r.state.is_finished()).map(Pull::subject);
            all.push(Did {
                about: p.subject(),
                title: p.title,
                became,
                said: None,
                cost: None,
                at,
                brought,
                undone_in,
            });
        }
    }
    for t in v.by::<Ticket>("assignee", &(&m.id, true), None, MOST)?.items {
        let Some(at) = t.closed_at.filter(|_| !by_pull.contains(&t.id)) else { continue };
        let became = match t.on_word() {
            Some(tickets::word::OnWord::Left) => Became::Partly,
            _ if t.category == Category::Done => Became::Done,
            _ => Became::Dropped,
        };
        all.push(Did {
            about: format!("ticket:{}", t.id),
            title: t.title,
            became,
            said: None,
            cost: None,
            at,
            brought: false,
            undone_in: None,
        });
    }
    let sessions = v.as_system("each is shown as far as they may see its run, below", |v| {
        v.by::<Session>("agent", &(&m.id,), None, MOST)
    })?;
    for s in sessions.items {
        let Some(r) = v.get::<Run>(&s.run)?.filter(|r| !r.rehearsal) else { continue };
        if !v.may_know_run(&r.id)? {
            continue;
        }
        let said = if s.ended_at.is_some() { said(v, &s)? } else { None };
        let became = match (&said, r.state) {
            (_, RunState::Cancelled | RunState::Cancelling) => Became::Stopped,
            (Some(o), _) if o.outcome == How::Done => Became::Done,
            (Some(o), _) if o.outcome == How::Partly => Became::Partly,
            (Some(_), _) => Became::Failed,
            (None, state) if state.is_final() => Became::Failed,
            (None, _) => Became::Open,
        };
        all.push(Did {
            about: format!("run:{}", r.id),
            title: r.name,
            became,
            said: said.map(|o| excerpt(&o.summary, BEGINNING)).filter(|s| !s.is_empty()),
            cost: Some(s.cost.saturating_add(s.lent)),
            at: s.ended_at.unwrap_or(s.started_at),
            brought: false,
            undone_in: None,
        });
    }
    for (about, s) in ::trouble::left_at(v, &m.id)? {
        let Some(t) = v.get::<Ticket>(&about.trim_start_matches("ticket:").to_owned())?.map(|t| t.at(v.now())) else {
            continue;
        };
        // It went on with it since, or its task or its pull request says what came of it.
        let has = t.assignee.as_ref() == Some(&m.id) || t.hold.as_ref().is_some_and(|h| h.holder == m.id);
        let task = s.run.as_ref().map(|r| format!("run:{r}"));
        if has || by_pull.contains(&t.id) || all.iter().any(|d| Some(&d.about) == task.as_ref()) {
            continue;
        }
        let said = crate::trouble::said_when_leaving(v, &s.on, 0)?;
        let became = Became::Left;
        let (title, at) = (t.title, s.at);
        all.push(Did { about, title, became, said, cost: None, at, brought: false, undone_in: None });
    }
    all.retain(|d| d.at >= from || d.became == Became::Open);
    all.sort_by(|a, b| (b.at, &a.about).cmp(&(a.at, &b.about)));
    Ok(all)
}
pub(crate) fn said(v: &View, s: &Session) -> Result<Option<Said>, Fault> {
    let step = v.get::<StepRun>(&(s.run.clone(), s.at, s.item))?;
    Ok(step.and_then(|x| serde_json::from_value(x.output).ok()))
}

/// The tasks it works on, with what it is at for those who may see that.
fn tasks(v: &View, agent: &str, last: &mut Vec<Last>) -> Result<Vec<Work>, Fault> {
    let all = v.as_system("each is shown as far as they may see its run, below", |v| {
        v.by::<Session>("agent", &(agent,), None, TASKS)
    })?;
    let mut work = Vec::new();
    for s in all.items {
        let Some(r) = v.get::<Run>(&s.run)?.filter(|r| !r.rehearsal) else { continue };
        let about = format!("run:{}", r.id);
        last.push(Last { at: s.ended_at.unwrap_or(s.started_at), about: about.clone() });
        if r.state.is_final() {
            continue;
        }
        let Some(step) = v.get::<StepRun>(&(s.run, s.at, s.item))? else { continue };
        let what = match step.state {
            StepState::Running => "It is working on this task.",
            StepState::Waiting => "This task waits.",
            StepState::Unknown => "Nobody knows whether something this task did was done.",
            _ => continue,
        };
        // Its step stays where it is while the run is paused, or while its program waits for money or its model.
        let held = r.state == RunState::Paused || r.stands.is_some();
        let what = if held { "This task waits." } else { what };
        let may_see = v.allow(Action::ViewTranscript, &r.place).is_ok() && v.may_know_run(&r.id)?;
        let at = s.plan.iter().find(|m| !m.done).map(|m| m.text.clone()).filter(|_| may_see);
        work.push(Work {
            about,
            title: Some(at.unwrap_or(r.name)),
            what: what.into(),
            goes_on: step.state == StepState::Running && !held,
            silent: false,
            held,
            since: s.started_at,
        });
    }
    Ok(work)
}

/// Questions it asked that nobody answered yet, with what each is about.
fn questions(v: &View, agent: &str) -> Result<Vec<(Work, Vec<String>)>, Fault> {
    let open = v.by::<Decision>("state", &(false,), None, MOST)?.items;
    let mine =
        open.into_iter().map(|d| d.at(v.now())).filter(|d| d.state == Outcome::Open && d.asked_by.member == agent);
    Ok(mine
        .map(|d| {
            let work = Work {
                about: d.subject(),
                title: Some(excerpt(&d.question, BEGINNING)),
                what: "It asked this, and waits for an answer.".into(),
                goes_on: false,
                silent: false,
                held: false,
                since: d.asked_at,
            };
            (work, d.about.into_iter().collect())
        })
        .collect())
}

fn waits(v: &View) -> Result<Vec<Waits>, Fault> {
    let mut all = Vec::new();
    for d in v.by::<Decision>("state", &(false,), None, MOST)?.items {
        let d = d.at(v.now());
        if d.state == Outcome::Open {
            all.push(Waits { about: d.subject(), agents: BTreeSet::from([d.asked_by.member]), since: d.asked_at });
        }
    }
    for f in flags::List::run(v, FlagsIn { run: None, agent: None, decided: false })?.items {
        let agents = f.flag.agents.into_iter().collect();
        all.push(Waits { about: format!("flag:{}", f.flag.id), agents, since: f.flag.at });
    }
    Ok(all)
}

/// Tasks that an agent takes part in and that have not ended.
fn unfinished(v: &View, agent: &str) -> Result<Vec<Run>, Fault> {
    let all = v.as_system("each run is read again as whoever asks, below", |v| {
        v.by::<Session>("agent", &(agent,), None, usize::MAX)
    })?;
    let mut ids: BTreeSet<String> = all.items.into_iter().map(|s| s.run).collect();
    // What it was given directly and has not begun.
    for r in v.by::<Run>("open", &(), None, usize::MAX)?.items {
        if v.get::<Workflow>(&r.workflow)?.is_some_and(|w| w.of_agent.as_deref() == Some(agent)) {
            ids.insert(r.id);
        }
    }
    let mut runs = Vec::new();
    for id in ids {
        runs.extend(v.get::<Run>(&id)?.filter(|r| !r.state.is_final()));
    }
    Ok(runs)
}

/// Tasks that were given to an agent, and those of others in which it has a part now.
pub fn at_work(v: &View, agent: &str) -> Result<Vec<Run>, Fault> {
    let mut all = Vec::new();
    for r in unfinished(v, agent)?.into_iter().filter(|r| !r.rehearsal) {
        let own = v.get::<Workflow>(&r.workflow)?.is_some_and(|w| w.of_agent.as_deref() == Some(agent));
        let mut has_part = own;
        for s in v.list::<Session>(&(&r.id,), None, usize::MAX)?.items.into_iter().filter(|s| s.agent == agent) {
            let step = v.get::<StepRun>(&(s.run, s.at, s.item))?;
            has_part |=
                step.is_some_and(|x| matches!(x.state, StepState::Running | StepState::Waiting | StepState::Unknown));
        }
        if has_part {
            all.push(r);
        }
    }
    Ok(all)
}

/// Everything an agent has open, with what becomes of it if the agent is retired (LIFE-8).
fn open(v: &View, m: &Member) -> Result<Vec<Left>, Fault> {
    let mut all = Vec::new();
    for t in tickets::life::open_for(v, &m.id)? {
        all.push(Left { about: t.subject(), title: t.title, how: LeftHow::PassedOn });
    }
    for p in v.by::<Pull>("author", &(&m.id, false), None, usize::MAX)?.items {
        all.push(Left { about: p.subject(), title: p.title, how: LeftHow::StaysOpen });
    }
    for r in unfinished(v, &m.id)? {
        all.push(Left { about: format!("run:{}", r.id), title: r.name, how: LeftHow::Stopped });
    }
    for d in decisions::asked_by(v, &m.id)? {
        all.push(Left { about: d.subject(), title: excerpt(&d.question, BEGINNING), how: LeftHow::Withdrawn });
    }
    for w in v.by::<Workflow>("place", &(), None, usize::MAX)?.items {
        // What it was given directly is listed as tasks.
        if w.owner == m.id && w.of_agent.is_none() {
            all.push(Left { about: format!("workflow:{}", w.id), title: w.name, how: LeftHow::Paused });
        }
    }
    Ok(all)
}
fn stopped(v: &View, m: &Member) -> Result<Option<Scope>, Fault> {
    for r in unfinished(v, &m.id)? {
        if engine::stopped(v, &r.place)? {
            return Ok(Some(r.place));
        }
    }
    Ok(None)
}

fn hand_over(tx: &mut Tx, m: &Member, to: Option<&Member>) -> Result<(), Fault> {
    let may = |tx: &Tx, place: &Scope, level: Level| match to {
        Some(to) if tx.level_for(&Actor::member(&to.id, "system"), place)? >= level => Ok(Some(to.id.clone())),
        _ => Ok::<_, Fault>(None),
    };
    for t in tickets::life::open_for(tx, &m.id)? {
        let to = may(tx, &Scope::team(&t.team), Level::Write)?;
        tickets::life::pass_on(tx, t, to)?;
    }
    for p in tx.by::<Pull>("author", &(&m.id, false), None, usize::MAX)?.items {
        let who = may(tx, &Scope::repo(&p.repo), Level::Read)?.map(Subject::Member);
        if let Some(who) = who.filter(|who| p.reviewers.iter().all(|a| a.who != *who)) {
            ::pulls::ops::AskReview::run(tx, ::pulls::ops::AskIn { pull: p.id, who: vec![who], take_back: false })?;
        }
    }
    end_tasks(tx, &m.id)
}
fn end_tasks(tx: &mut Tx, agent: &str) -> Result<(), Fault> {
    for r in unfinished(tx, agent)? {
        engine::stop(tx, &r.id, "An agent that worked on it was retired.")?;
    }
    Ok(())
}

/// Whoever is no longer here holds nothing. An agent's tasks end with it, and nobody has to answer
/// what it asked.
pub fn on_leaving(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != "member.removed" {
        return Ok(());
    }
    let Some(m) = tx.get::<Member>(&e.data["member"].as_str().unwrap_or_default().to_owned())? else {
        return Ok(());
    };
    for t in tickets::life::open_for(tx, &m.id)? {
        tickets::life::pass_on(tx, t, None)?;
    }
    if m.is_agent() {
        end_tasks(tx, &m.id)?;
        decisions::withdraw_for_member(tx, &m.id)?;
    }
    Ok(())
}
