//! What comes directly before and after each thing. An area whose things are part of how work gets
//! done adds them here. See `find::trace`.

use ::chat::model::Message;
use ::code::releases::Release;
use ::evidence::format::Ended;
use ::evidence::model::Batch;
use ::find::trace::{Around, Links, Stage, TraceState, Traced};
use ::pulls::{Pull, State};
use kernel::*;
use std::collections::BTreeMap;
use tickets::model::{Category, Pull as Closing, Ticket};
use workflows::deploy::{self, Deployment};
use workflows::model::{DeploymentState, Run, RunState};

/// How many of each kind are followed from one thing.
const MOST: usize = 100;

pub fn links() -> Links {
    Links(around)
}

fn around(v: &View, subject: &str) -> Result<Option<Around>, Fault> {
    let Some((kind, id)) = subject.split_once(':') else { return Ok(None) };
    let id = id.to_owned();
    match kind {
        "ticket" => v.get::<Ticket>(&id)?.map(|t| ticket(v, subject, t)).transpose(),
        "pull" => {
            let p = id.parse().ok().map(|id| v.get::<Pull>(&id)).transpose()?.flatten();
            p.map(|p| pull(v, subject, p)).transpose()
        }
        "run" => v.get::<Run>(&id)?.map(|r| run(v, subject, r)).transpose(),
        "message" => Ok(::chat::spot::message_by_id(v, &id)?.map(|m| message(v, m)).transpose()?.flatten()),
        "release" => {
            let key = id.split_once('/').map(|(repo, id)| (repo.to_owned(), id.to_owned()));
            Ok(key.map(|k| v.get::<Release>(&k)).transpose()?.flatten().map(|r| release(v, r)).transpose()?.flatten())
        }
        "deployment" => v.get::<Deployment>(&id)?.map(|d| deployment(v, d)).transpose(),
        _ => Ok(None),
    }
}

fn ticket(v: &View, subject: &str, t: Ticket) -> Result<Around, Fault> {
    let (what, state) = match t.category {
        Category::Done => ("Done", TraceState::Good),
        Category::Cancelled => ("Cancelled", TraceState::Off),
        Category::Duplicate => ("Duplicate", TraceState::Off),
        Category::InProgress => ("In progress", TraceState::Going),
        Category::InReview => ("In review", TraceState::Going),
        Category::Triage | Category::Backlog | Category::NotStarted => ("Not started", TraceState::Waiting),
    };
    let mut a = Around::default();
    let said = v.by::<Message>("object", &(subject,), None, MOST)?.items;
    let said: Vec<String> =
        said.iter().filter(|m| m.became.iter().any(|b| b == subject)).map(Message::subject).collect();
    let is_said = !said.is_empty();
    a.before.extend(said);
    match (&t.parent, &t.created_by.run) {
        (None, None) if is_said => {}
        (None, None) => a.items.push(Traced {
            stage: Stage::Request,
            about: subject.into(),
            title: t.title.clone(),
            what: "Asked for".into(),
            state: TraceState::Good,
            by: Some(t.created_by.clone()),
            at: t.created_at,
        }),
        (parent, run) => {
            a.before.extend(parent.iter().map(|p| format!("ticket:{p}")));
            a.before.extend(run.iter().map(|r| format!("run:{r}")));
        }
    }
    a.items.push(Traced {
        stage: Stage::Ticket,
        about: subject.into(),
        title: t.title,
        what: what.into(),
        state,
        by: t.hold.map(|h| h.holder).or(t.assignee).map(|m| Author { member: m, client: None, run: None }),
        at: t.closed_at.unwrap_or(t.updated_at),
    });
    for closed in [false, true] {
        let parts = v.by::<Ticket>("parent", &(&t.id, closed), None, MOST)?.items;
        a.after.extend(parts.into_iter().map(|t| format!("ticket:{}", t.id)));
    }
    let runs = v.by::<Run>("subject", &(subject,), None, MOST)?.items;
    a.after.extend(runs.into_iter().map(|r| format!("run:{}", r.id)));
    let pulls = v.by::<Closing>("closes", &(&t.id,), None, MOST)?.items;
    // A link counts only from someone who may close the ticket (LIFE-1).
    a.after.extend(pulls.into_iter().filter(|p| p.counts).map(|p| format!("pull:{}", p.id)));
    Ok(a)
}

fn pull(v: &View, subject: &str, p: Pull) -> Result<Around, Fault> {
    let (what, state) = match p.state {
        State::Draft => ("Draft", TraceState::Waiting),
        State::Open if p.needs_work => ("Needs work", TraceState::Bad),
        State::Open => ("Open", TraceState::Going),
        State::Queued => ("In the merge queue", TraceState::Going),
        State::Merged => ("Merged", TraceState::Good),
        State::Closed => ("Closed", TraceState::Off),
    };
    let mut a = Around::default();
    a.items.push(Traced {
        stage: Stage::PullRequest,
        about: subject.into(),
        title: p.title.clone(),
        what: what.into(),
        state,
        by: Some(p.author.clone()),
        at: p.created_at,
    });
    let mut commits = vec![(p.from.repo.clone(), p.head.to_string())];
    commits.extend(p.trial.as_ref().and_then(|t| t.commit).map(|c| (p.repo.clone(), c.to_string())));
    if let Some(l) = &p.landed {
        commits.push((p.repo.clone(), l.commit.to_string()));
        a.items.push(Traced {
            stage: Stage::Merge,
            about: subject.into(),
            title: p.into.clone(),
            what: "Merged".into(),
            state: TraceState::Good,
            by: Some(l.by.clone()),
            at: l.at,
        });
    }
    if p.links_count {
        a.before.extend(p.closes.iter().map(|t| format!("ticket:{t}")));
    }
    a.before.extend(p.author.run.iter().map(|r| format!("run:{r}")));
    commits.sort();
    commits.dedup();
    let mut said = BTreeMap::new();
    for (repo, commit) in &commits {
        for r in v.by::<Run>("contents", &(repo, commit), None, MOST)?.items {
            a.items.push(shown(&r));
        }
        // Only what each tool said last.
        for b in v.by::<Batch>("commit", &(repo, commit), None, MOST)?.items {
            if said.get(&b.tool).is_none_or(|last: &Batch| last.seq < b.seq) {
                said.insert(b.tool.clone(), b);
            }
        }
    }
    for b in said.into_values() {
        a.items.push(evidence(v, b)?);
    }
    a.after.extend(v.by::<Release>("brings", &(subject,), None, MOST)?.items.iter().map(::code::releases::subject));
    if let Some(l) = &p.landed {
        let there = deploy::bringing(v, &p.repo, &l.commit.to_string(), l.at)?;
        a.after.extend(there.iter().map(|d| deploy::subject(&d.id)));
    }
    Ok(a)
}

/// What one tool said about one version. It leads to what failed, if something did.
fn evidence(v: &View, b: Batch) -> Result<Traced, Fault> {
    let (what, state) = match (b.failed, b.undecided) {
        (0, 0) => ("Passed", TraceState::Good),
        (0, _) => ("Undecided", TraceState::Waiting),
        _ => ("Failed", TraceState::Bad),
    };
    let first = match state {
        TraceState::Good => 0,
        _ => {
            let ended = if b.failed > 0 { Ended::Failed } else { Ended::Undecided };
            ::evidence::intake::load(v, &b)?.items.iter().position(|i| i.ended == ended).unwrap_or(0)
        }
    };
    Ok(Traced {
        stage: Stage::Evidence,
        about: format!("evidence:{}.{first}", b.id),
        title: b.tool,
        what: what.into(),
        state,
        by: Some(b.by),
        at: b.at,
    })
}

/// A message that something was made from is where it was asked for.
fn message(v: &View, m: Message) -> Result<Option<Around>, Fault> {
    if m.deleted_by.is_some() || m.became.is_empty() || !::chat::spot::is_kept(v, &m)? {
        return Ok(None);
    }
    let asked = Traced {
        stage: Stage::Request,
        about: m.subject(),
        title: ::chat::text::excerpt(&m.text, 120),
        what: "Asked for in Talk".into(),
        state: TraceState::Good,
        by: Some(m.author()),
        at: m.at,
    };
    Ok(Some(Around { items: vec![asked], after: m.became, ..Around::default() }))
}

fn release(v: &View, r: Release) -> Result<Option<Around>, Fault> {
    let (what, state) = match r.published_at {
        Some(_) => ("Released", TraceState::Good),
        None if v.level(&r.scope())? < Level::Write => return Ok(None),
        None => ("Draft", TraceState::Waiting),
    };
    let item = Traced {
        stage: Stage::Release,
        about: ::code::releases::subject(&r),
        title: if r.title.trim().is_empty() { r.tag } else { r.title },
        what: what.into(),
        state,
        by: Some(r.made_by),
        at: r.published_at.unwrap_or(r.made_at),
    };
    let before = r.pulls.into_iter().map(|p| p.subject).collect();
    Ok(Some(Around { items: vec![item], before, ..Around::default() }))
}

fn deployment(v: &View, d: Deployment) -> Result<Around, Fault> {
    use DeploymentState as S;
    let (what, state) = match d.state {
        S::Waiting => ("Waiting for its turn", TraceState::Waiting),
        S::Approval => ("Waiting for approval", TraceState::Waiting),
        S::InProgress => ("On its way", TraceState::Going),
        S::Paused => ("Paused", TraceState::Waiting),
        S::Live => ("Live", TraceState::Good),
        S::RollingBack => ("Going back", TraceState::Bad),
        S::RolledBack => ("Rolled back", TraceState::Bad),
        S::Failed => ("Failed", TraceState::Bad),
        S::Replaced => ("Was live", TraceState::Good),
        S::Rejected => ("Refused", TraceState::Off),
        S::Withdrawn => ("Withdrawn", TraceState::Off),
    };
    let item = Traced {
        stage: Stage::Deployment,
        about: deploy::subject(&d.id),
        title: format!("{} to {}", d.name, d.target),
        what: what.into(),
        state,
        by: Some(d.asked_by.clone()).filter(|a| !a.member.is_empty()),
        at: d.live_at.unwrap_or(d.created_at),
    };
    let before = deploy::detail(v, d)?.brings.into_iter().map(|b| b.pull).collect();
    Ok(Around { items: vec![item], before, ..Around::default() })
}

fn shown(r: &Run) -> Traced {
    let (what, state) = match r.state {
        // Its agent said that a part is left, so there is more to come.
        RunState::Succeeded if r.partly => ("Partly done", TraceState::Going),
        RunState::Succeeded => ("Succeeded", TraceState::Good),
        RunState::Failed => ("Failed", TraceState::Bad),
        RunState::Cancelled => ("Cancelled", TraceState::Off),
        _ => ("Running", TraceState::Going),
    };
    Traced {
        stage: Stage::Run,
        about: format!("run:{}", r.id),
        title: r.name.clone(),
        what: what.into(),
        state,
        by: r.asked_by.clone().map(|m| Author { member: m, client: None, run: None }),
        at: r.created_at,
    }
}
fn run(v: &View, subject: &str, r: Run) -> Result<Around, Fault> {
    let pulls = crate::queue::pulls_of(v, &r)?;
    let mut a = Around { items: vec![shown(&r)], ..Around::default() };
    let cause = r.cause.event["subject"].as_str().unwrap_or_default();
    a.belongs_to = pulls.into_iter().map(|p| format!("pull:{p}")).collect();
    if cause.starts_with("ticket:") {
        a.before.push(cause.into());
    }
    a.before.extend(r.cause.run.iter().map(|r| format!("run:{r}")));
    a.belongs_to.retain(|p| p != subject);
    Ok(a)
}
