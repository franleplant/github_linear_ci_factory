//! What each piece of work came from, for finding whose wish it serves. An area in which agents work
//! adds its things here. See `find::wish`.

use ::chat::model::{Decision, Message};
use ::chat::spot::{is_kept, message_by_id};
use ::find::wish::{End, Link, Open, Whose, Wishes};
use ::pulls::model::{Review, Verdict};
use ::pulls::{Pull, State};
use kernel::access::Subject;
use kernel::*;
use tickets::direction::GoalVersion;
use tickets::model::{Category, Pull as Closing, Ticket};
use tickets::projects::{Initiative, Project, ProjectState};
use workflows::model::{Run, StartedBy, Workflow};

/// How many of each kind are followed from one thing.
const MOST: usize = 100;
/// How far back the edits of one ticket are looked at.
const EDITS: usize = 50;
/// For how long merged work that nobody asked for is pointed out, in milliseconds.
const LATELY: u64 = 7 * 24 * 3_600_000;
/// The parts of a ticket that say what is asked for.
const TEXT: [&str; 3] = ["title", "description", "criteria"];

pub fn wishes() -> Wishes {
    Wishes { link, open }
}

fn link(v: &View, about: &str) -> Result<Option<Link>, Fault> {
    let Some((kind, id)) = about.split_once(':') else { return Ok(None) };
    let id = id.to_owned();
    match kind {
        "run" => v.get::<Run>(&id)?.map(|r| run(v, r)).transpose(),
        "pull" => {
            let p = id.parse().ok().map(|id| v.get::<Pull>(&id)).transpose()?.flatten();
            p.map(|p| pull(v, p)).transpose()
        }
        "ticket" => v.get::<Ticket>(&id)?.map(|t| ticket(v, t.at(v.now()))).transpose(),
        "decision" => v.get::<Decision>(&id)?.map(|d| decision(v, d)).transpose(),
        "message" => {
            let m = message_by_id(v, &id)?.filter(|m| m.deleted_by.is_none());
            let Some(m) = m else { return Ok(None) };
            Ok(if is_kept(v, &m)? { Some(message(v, m)?) } else { None })
        }
        "project" => v.get::<Project>(&id)?.map(|p| project(v, p)).transpose(),
        "initiative" => v.get::<Initiative>(&id)?.map(|i| initiative(v, i)).transpose(),
        _ => Ok(None),
    }
}

/// Everyone can know who is a member, and who answers for an agent.
fn member(v: &View, id: &str) -> Result<Option<Member>, Fault> {
    v.as_system("only what kind of member it is, and who answers for it", |v| v.get::<Member>(&id.to_owned()))
}
fn is_person(v: &View, id: &str) -> Result<bool, Fault> {
    Ok(member(v, id)?.is_some_and(|m| !m.is_agent()))
}
/// Whoever answers for what this member does: a person themselves, and a sponsor for an agent.
fn answers(v: &View, id: &str) -> Result<Option<Subject>, Fault> {
    Ok(member(v, id)?.and_then(|m| if m.is_agent() { m.sponsor } else { Some(Subject::Member(m.id)) }))
}
fn author(member: &str) -> Author {
    Author { member: member.into(), client: None, run: None }
}

fn run(v: &View, r: Run) -> Result<Link, Fault> {
    let w = v.as_system("who answers for the workflow is told to whoever sees its run", |v| {
        v.get::<Workflow>(&r.workflow)
    })?;
    let (agent, owner) = w.map(|w| (w.of_agent, w.owner)).unwrap_or_default();
    let subject = r.cause.event["subject"].as_str().unwrap_or_default().to_owned();
    let about = |kinds: &[&str]| Some(subject.clone()).filter(|s| kinds.iter().any(|k| s.starts_with(k)));
    let asked = r.cause.author.as_ref().map(|a| a.member.clone()).or_else(|| r.asked_by.clone());
    let person = match &asked {
        Some(a) if is_person(v, a)? => Some(a.clone()),
        _ => None,
    };
    let mut l = Link {
        title: r.name.clone(),
        at: r.created_at,
        began: (!r.state.is_final()).then_some(r.created_at),
        reacts: true,
        serves: about(&["ticket:", "pull:", "decision:"]).into_iter().collect(),
        ..Link::default()
    };
    // The same rule as when it started, with who it is now.
    let outside = asked.as_ref().filter(|_| agent.is_some() && person.is_none() && r.cause.run.is_none());
    let now = answers(v, outside.unwrap_or(&owner))?;
    l.accountable = r.answers.clone().or_else(|| now.clone());
    l.accountable_now = now.filter(|n| l.accountable.as_ref() != Some(n));
    l.from.extend(r.cause.run.iter().chain(&r.cause.repeats).chain(&r.cause.replays).map(|r| format!("run:{r}")));
    // Whoever may see the run may not see all that it was told.
    if v.may_know_run(&r.id)? {
        l.words = r.inputs.get("task").and_then(|t| t.as_str()).map(Into::into).filter(|_| agent.is_some());
    }
    if let Some(agent) = agent {
        // It was told what to do in a message, or because of something else that says why.
        l.from.extend(about(&["message:"]));
        if person.is_none() {
            l.from.extend(about(&["ticket:", "pull:", "decision:"]));
        }
        l.end = person.is_some().then_some(End::Person);
        (l.what, l.by) = if r.cause.run.is_some() {
            ("An agent asked it for help.".into(), Some(author(&agent)))
        } else {
            ("Asked for this.".into(), r.cause.author.clone().or_else(|| asked.as_deref().map(author)))
        };
        return Ok(l);
    }
    l.end = Some(End::Workflow);
    match (r.cause.by, person) {
        (StartedBy::Hand, Some(p)) => {
            l.end = Some(End::Person);
            l.what = "Started this workflow by hand.".into();
            l.by = r.cause.author.clone().or(Some(author(&p)));
        }
        (by, _) => {
            l.what = match by {
                StartedBy::Event => "This workflow started because of something that happened.",
                StartedBy::Schedule => "This workflow starts at set times.",
                StartedBy::Request => "This workflow started because of a request from outside.",
                StartedBy::Hand => "An agent started this workflow.",
                StartedBy::Workflow => "Another run started this workflow.",
                StartedBy::Plumbline => "Plumbline started this workflow.",
            }
            .into();
            l.by = Some(author(&owner)).filter(|a| !a.member.is_empty());
            // What it reacts to can be someone's wish. If it is not, the workflow is.
            l.from.extend(about(&["ticket:", "message:"]));
        }
    }
    Ok(l)
}

/// Merged, still there, and no person merged or approved it.
fn unseen(v: &View, p: &Pull) -> Result<bool, Fault> {
    let Some(landed) = p.landed.as_ref().filter(|_| p.state == State::Merged) else { return Ok(false) };
    if !landed.automatic && landed.by.run.is_none() && is_person(v, &landed.by.member)? {
        return Ok(false);
    }
    v.as_system("only whether a person looked at it, or it was taken back", |v| {
        for r in v.list::<Review>(&(p.id,), None, usize::MAX)?.items {
            if r.verdict == Verdict::Approve && r.set_aside.is_none() && is_person(v, &r.by.member)? {
                return Ok(false);
            }
        }
        Ok(v.by::<Pull>("reverts", &(p.id,), None, usize::MAX)?.items.iter().all(|r| r.landed.is_none()))
    })
}

fn pull(v: &View, p: Pull) -> Result<Link, Fault> {
    let unseen = unseen(v, &p)?;
    let mut l = Link {
        unseen,
        title: p.title,
        by: Some(p.author.clone()),
        at: p.created_at,
        words: Some(p.description),
        began: matches!(p.state, State::Draft | State::Open | State::Queued).then_some(p.created_at),
        accountable: answers(v, &p.author.member)?,
        serves: p.closes.iter().map(|t| format!("ticket:{t}")).collect(),
        ..Link::default()
    };
    if is_person(v, &p.author.member)? {
        (l.end, l.what) = (Some(End::Person), "Opened this pull request.".into());
        return Ok(l);
    }
    l.what = "Made this change.".into();
    l.from.extend(p.author.run.iter().map(|r| format!("run:{r}")));
    l.from.extend(l.serves.iter().cloned());
    // A branch can be named after its ticket, as in `k3f9a-round-prices`.
    let name = p.from.branch.rsplit('/').next().unwrap_or_default();
    if let Some((id, _)) = name.split_once('-')
        && v.get::<Ticket>(&id.to_owned())?.is_some()
    {
        l.from.push(format!("ticket:{id}"));
    }
    if let Some(asked) = p.asked_by
        && is_person(v, &asked)?
    {
        l.end = Some(End::Person);
        l.accountable = Some(Subject::Member(asked));
    }
    Ok(l)
}

/// When people confirmed or corrected what pull requests for a ticket had assumed, and who. The ticket then says
/// so too, which edits it. A correction sends the pull request back, which says so itself.
fn settled(v: &View, ticket: &str) -> Result<Vec<(u64, String)>, Fault> {
    v.as_system("only when it was settled is used, to tell it from a new request", |v| {
        let mut out = vec![];
        let all = v.by::<Closing>("closes", &(&ticket.to_owned(),), None, usize::MAX)?.items;
        let only_one = all.len() == 1;
        for p in all {
            // One on another service is no pull request here.
            let Ok(pull) = p.id.parse() else { continue };
            for d in ::pulls::doubts::all(v, pull)? {
                // Another pull request for the same ticket does not know what was corrected on this one.
                out.extend(d.settled.filter(|s| only_one || s.correction.is_none()).map(|s| (s.at, s.by.member)));
            }
        }
        Ok(out)
    })
}

fn ticket(v: &View, t: Ticket) -> Result<Link, Fault> {
    let about = t.subject();
    let holder = t.hold.as_ref().map(|h| h.holder.clone());
    let (mut changed, mut wanted, mut handed_in, mut by_agent) = (None, false, None, false);
    let mut began = holder.as_ref().map(|_| t.created_at);
    let edited = TEXT.iter().any(|f| t.changed.get(*f).is_some_and(|s| *s > t.created_seq));
    let of_agent = !is_person(v, &t.created_by.member)?;
    // A run that made it leads further by itself, so only few tickets take this.
    if edited || of_agent && t.created_by.run.is_none() {
        let mut taken = false;
        let settled = if edited { settled(v, &t.id)? } else { vec![] };
        for h in v.history(&about, None, EDITS)? {
            let is_text = |f: &serde_json::Value| f.as_str().is_some_and(|f| TEXT.contains(&f));
            match h.event.kind.as_str() {
                "ticket.changed" if h.event.data["fields"].as_array().is_some_and(|f| f.iter().any(is_text)) => {
                    // Saying whether the work assumed right is part of looking at it, and no new wish (PR-19).
                    let as_assumed = settled.contains(&(h.at, h.actor.member.clone()));
                    if holder.as_ref() != Some(&h.actor.member) && !as_assumed {
                        changed = changed.max(Some(h.at));
                        // A person has to know what agents and programs make of it.
                        by_agent |=
                            h.actor.run.is_some() || h.actor.client.is_some() || !is_person(v, &h.actor.member)?;
                    }
                }
                "ticket.moved" if h.event.data["to"] == "in_review" => handed_in = handed_in.max(Some(h.at)),
                "ticket.claimed" | "ticket.taken_over" if began.is_some() && !taken => {
                    (began, taken) = (Some(h.at), true);
                }
                // Giving it to someone, or accepting it, is how people say that something is to be done.
                "ticket.assigned" | "ticket.accepted" => {
                    wanted |= of_agent && h.actor.run.is_none() && is_person(v, &h.actor.member)?;
                }
                _ => {}
            }
        }
    }
    // What changed while an agent worked on it was told to it (`bridges::meanwhile`). Once its work is handed in,
    // nobody listens any more.
    let at_work = changed.is_some() && !by_agent && (t.category == Category::InProgress || changed < handed_in);
    let told = match holder.as_ref().filter(|_| at_work) {
        Some(h) if !is_person(v, h)? => Some(h.clone()),
        _ => None,
    };
    // Only a goal that changed asks whether whoever works on it knows.
    let mut heard = None;
    if let (Some(holder), Some(project)) = (&holder, &t.project)
        && goal_changed(v, project)?.is_some()
    {
        let all = v.history(&about, None, EDITS)?;
        heard = all.iter().filter(|h| &h.actor.member == holder).map(|h| h.at).max();
        // What they say there is recorded with the message.
        let said = v.by::<Message>("by", &(holder,), None, EDITS)?.items;
        heard = heard.max(said.iter().find(|m| m.conversation == about).map(|m| m.at));
    }
    let over = t.closed_at.filter(|_| t.category.is_closed() && t.category != Category::Duplicate);
    let over_by = match over {
        Some(_) => v.history(&about, None, EDITS)?.into_iter().find(|h| h.event.kind == "ticket.closed"),
        None => None,
    };
    let mut l = Link {
        words: Some(if t.description.trim().is_empty() { t.title.clone() } else { t.description }),
        title: t.title,
        what: "Asked for this in a ticket.".into(),
        by: Some(t.created_by.clone()),
        at: t.created_at,
        accountable: answers(v, &t.created_by.member)?,
        over,
        over_by: over_by.and_then(|h| h.actor.run).map(|r| format!("run:{r}")),
        changed,
        told,
        heard,
        began,
        ..Link::default()
    };
    l.serves.extend(t.parent.iter().map(|p| format!("ticket:{p}")));
    l.serves.extend(t.project.iter().map(|p| format!("project:{p}")));
    if !of_agent {
        l.end = Some(End::Person);
        return Ok(l);
    }
    l.what = "Made this ticket.".into();
    l.end = wanted.then_some(End::Person);
    l.from.extend(t.created_by.run.iter().map(|r| format!("run:{r}")));
    let said = v.by::<Message>("object", &(&about,), None, MOST)?.items;
    l.from.extend(said.iter().filter(|m| m.became.contains(&about)).map(Message::subject));
    l.from.extend(l.serves.iter().cloned());
    Ok(l)
}

fn decision(v: &View, d: Decision) -> Result<Link, Fault> {
    let by = d.asked_by;
    let mut l = Link {
        title: d.question,
        what: "Asked this question.".into(),
        at: d.asked_at,
        accountable: answers(v, &by.member)?,
        end: is_person(v, &by.member)?.then_some(End::Person),
        serves: d.about.clone(),
        ..Link::default()
    };
    l.from.extend(by.run.iter().chain(&d.run).map(|r| format!("run:{r}")));
    l.from.extend(d.about);
    l.by = Some(by);
    Ok(l)
}

fn message(v: &View, m: Message) -> Result<Link, Fault> {
    let person = is_person(v, &m.by)?;
    let asked = match &m.asked_by {
        Some(a) => is_person(v, a)?,
        None => false,
    };
    let mut l = Link {
        title: ::chat::text::excerpt(&m.text, 120),
        what: "Wrote this.".into(),
        by: Some(m.author()),
        at: m.at,
        accountable: answers(v, if asked { m.asked_by.as_deref().unwrap_or(&m.by) } else { &m.by })?,
        end: (person || asked).then_some(End::Person),
        changed: m.edited_at,
        ..Link::default()
    };
    if !person {
        l.from.extend(m.run.iter().map(|r| format!("run:{r}")));
        // Before it, whoever began the thread, or what the discussion is about.
        l.from.push(match m.conversation.strip_prefix("thread:") {
            Some(first) => format!("message:{first}"),
            None => m.conversation.clone(),
        });
    }
    l.words = Some(m.text);
    Ok(l)
}

/// When the goal of a project was last changed. The first one is no change.
fn goal_changed(v: &View, project: &str) -> Result<Option<u64>, Fault> {
    let last = v.list::<GoalVersion>(&(&project.to_owned(),), None, 1)?.items;
    Ok(last.first().filter(|g| g.seq > 0).map(|g| g.at))
}
fn project(v: &View, p: Project) -> Result<Link, Fault> {
    let by_person = is_person(v, &p.created_by.member)?;
    let mut l = Link {
        title: p.name,
        what: "Set this goal.".into(),
        at: p.created_at,
        accountable: answers(v, p.lead.as_ref().unwrap_or(&p.created_by.member))?,
        words: Some(p.goal),
        end: by_person.then_some(End::Goal),
        changed: goal_changed(v, &p.id)?,
        over: p.ended_at.filter(|_| matches!(p.state, ProjectState::Done | ProjectState::Cancelled)),
        serves: p.initiative.iter().map(|i| format!("initiative:{i}")).collect(),
        ..Link::default()
    };
    if !by_person {
        l.from.extend(p.created_by.run.iter().map(|r| format!("run:{r}")));
        l.from.extend(l.serves.iter().cloned());
    }
    l.by = Some(p.created_by);
    Ok(l)
}
fn initiative(v: &View, i: Initiative) -> Result<Link, Fault> {
    Ok(Link {
        title: i.name,
        what: "Answers for this goal.".into(),
        at: i.created_at,
        accountable: answers(v, &i.owner)?,
        words: Some(i.goal),
        end: is_person(v, &i.owner)?.then_some(End::Goal),
        by: Some(author(&i.owner)),
        // It is not kept when it ended, only that it did.
        over: i.over.then_some(i.created_at),
        ..Link::default()
    })
}

/// The runs that go on, of workflows that these people and agents answer for if `of_whom` asks for
/// theirs. Hundreds can go on, and everyone's start page asks for their own (QUAL-1).
fn going(v: &View, of_whom: Option<Whose>, agents: &[Member]) -> Result<Vec<Run>, Fault> {
    let whose = if v.is_put_again(workflows::model::BY_OWNER)? { of_whom } else { None };
    let Some((me, _)) = whose else {
        return Ok(v.by::<Run>("going", &(), None, usize::MAX)?.items);
    };
    let mut all = Vec::new();
    for owner in agents.iter().map(|a| a.id.as_str()).chain([me]) {
        let theirs = v.as_system("only which runs to look at, each as whoever asks", |v| {
            v.by::<Workflow>(workflows::model::BY_OWNER, &(owner,), None, usize::MAX)
        })?;
        for w in theirs.items {
            let runs = v.by::<Run>("unfinished", &(&w.id,), None, usize::MAX)?.items;
            all.extend(runs.into_iter().filter(|r| r.trial.is_none()));
        }
    }
    Ok(all)
}

fn open(v: &View, of_whom: Option<Whose>) -> Result<Vec<Open>, Fault> {
    let is_theirs = |s: Option<&Subject>| match (of_whom, s) {
        (None, _) => true,
        (Some((me, _)), Some(Subject::Member(m))) => m == me,
        (Some((_, teams)), Some(Subject::Team(t))) => teams.contains(t),
        (Some(_), None) => false,
    };
    let mut all = Vec::new();
    let agents: Vec<Member> = match of_whom {
        None => v.list::<Member>(&(), None, usize::MAX)?.items,
        Some((me, teams)) => {
            let mut found = v.by::<Member>("sponsor", &("member", me), None, usize::MAX)?.items;
            for t in teams {
                found.extend(v.by::<Member>("sponsor", &("team", t), None, usize::MAX)?.items);
            }
            found
        }
    };
    for a in agents.iter().filter(|a| a.is_agent()) {
        let mine = |about: String| Open { about, by: a.id.clone() };
        let held = v.by::<Ticket>("holder", &(&a.id,), None, MOST)?.items;
        all.extend(held.into_iter().map(|t| t.at(v.now())).filter(|t| t.hold.is_some()).map(|t| mine(t.subject())));
        all.extend(v.by::<Pull>("author", &(&a.id, false), None, MOST)?.items.iter().map(|p| mine(p.subject())));
        let merged = v.by::<Pull>("author", &(&a.id, true), None, MOST)?.items;
        let lately = |p: &&Pull| p.landed.as_ref().is_some_and(|l| l.at + LATELY > v.now());
        for p in merged.iter().filter(lately) {
            if unseen(v, p)? {
                all.push(mine(p.subject()));
            }
        }
    }
    for r in going(v, of_whom, &agents)?.into_iter().filter(|r| r.has_agent) {
        let w = v.as_system("who answers for the workflow is told to whoever sees its run", |v| {
            v.get::<Workflow>(&r.workflow)
        })?;
        let Some(w) = w else { continue };
        if is_theirs(answers(v, &w.owner)?.as_ref()) {
            all.push(Open { about: format!("run:{}", r.id), by: w.of_agent.unwrap_or(w.owner) });
        }
    }
    Ok(all)
}
