//! Pull requests and tickets, connected. A ticket follows the pull requests that close it, and a
//! pull request waits for what those tickets wait on.

use ::pulls::others::{Others, Wait};
use ::pulls::{Pull, State};
use agents::quality::Became;
use code::brought::{Included, Merged};
use code::model::Repo;
use kernel::*;
use std::collections::BTreeSet;
use tickets::links::On;
use tickets::model::{Pull as Known, PullState, Ticket};

pub fn others() -> Others {
    Others {
        waits,
        flagged,
        evidence: crate::evidence::lacks,
        enqueue: Some(::queue::enqueue),
        ..Others::default()
    }
}

fn waits(v: &View, p: &Pull) -> Result<Vec<Wait>, Fault> {
    let mut out = Vec::new();
    for on in tickets::outside::holds_up(v, &p.id.to_string())? {
        out.extend(match on {
            On::Ticket(id) => v.get::<Ticket>(&id)?.map(|t| Wait { on: t.subject(), scope: t.scope() }),
            On::Outside(_, id) => {
                let known = v.get::<Known>(&id)?;
                known.map(|k| Wait { on: format!("pull:{id}"), scope: k.scope })
            }
        });
    }
    Ok(out)
}

/// The tickets a branch is for: those that its open pull requests close, and the one it is named
/// after, as in `k3f9a-round-prices`.
pub fn may_push(v: &View, repo: &Repo, branch: &str) -> Result<(), Fault> {
    if branch == repo.default_branch {
        return Ok(());
    }
    let mut tickets = v.as_system("which tickets the branch is for decides who may push", |v| {
        let from = v.by::<Pull>("from", &(&repo.id, branch), None, usize::MAX)?.items;
        Ok(from.into_iter().filter(|p| p.links_count).flat_map(|p| p.closes).collect::<BTreeSet<_>>())
    })?;
    let name = branch.rsplit('/').next().unwrap_or(branch);
    if let Some((id, _)) = name.split_once('-') {
        // Whoever cannot see it does not find out here that it exists.
        tickets.extend(v.get::<Ticket>(&id.to_owned())?.map(|t| t.id));
    }
    tickets.iter().try_for_each(|t| tickets::life::may_push(v, t, branch))
}

/// What a commit's page, a line of code and a release say about the pull request behind them.
pub fn merged() -> Merged {
    Merged { about }
}
fn about(v: &View, subject: &str) -> Result<Option<Included>, Fault> {
    let id = subject.strip_prefix("pull:").and_then(|id| id.parse::<u64>().ok());
    let pull = id.map(|id| v.get::<Pull>(&id)).transpose()?.flatten();
    Ok(pull.map(|p| Included {
        subject: p.subject(),
        title: p.title,
        by: p.author.member,
        tickets: p.closes.iter().map(|t| format!("ticket:{t}")).collect(),
    }))
}

pub fn connect(r: Registry) -> Registry {
    r.reaction(react).reaction(count).reaction(flags)
}

/// The flags on the work behind a pull request that keep this version from merging (FAC-30).
fn flagged(v: &View, p: &Pull) -> Result<Vec<String>, Fault> {
    let known = p.author.run.iter().chain(p.contributors.iter().filter_map(|c| c.run.as_ref())).cloned();
    let runs = agents::flags::runs_on(v, &p.subject(), known)?;
    agents::flags::holding(v, &runs, &p.head.to_string())
}
/// A flag, or a decision about one, may stop a pull request or let it go on.
fn flags(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let about = match e.kind.as_str() {
        "flag.raised" | "flag.changed" => {
            let id = e.data["flag"].as_str().unwrap_or_default().to_owned();
            tx.get::<agents::flags::Flag>(&id)?.into_iter().collect()
        }
        "flag.watching" => agents::flags::unsettled(tx)?,
        _ => return Ok(()),
    };
    let mut pulls = std::collections::BTreeSet::new();
    for f in about {
        let known = agents::flags::reaches(tx, &f.runs)?;
        pulls.extend(known.iter().filter_map(|s| s.strip_prefix("pull:")?.parse::<u64>().ok()));
    }
    for id in pulls {
        match tx.get::<Pull>(&id)? {
            Some(p) if p.state == State::Queued => {
                if let Some(e) = ::queue::line::entry_of(tx, id)? {
                    ::queue::line::recheck(tx, &e)?;
                }
            }
            Some(_) => ::pulls::life::touched(tx, id)?,
            None => {}
        }
    }
    Ok(())
}

/// Tells the agents' area what became of a change that a run made (FAC-22).
fn count(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let id = e.data["pull"].as_u64().filter(|_| e.kind.starts_with("pull."));
    let Some(p) = id.map(|id| tx.get::<Pull>(&id)).transpose()?.flatten() else { return Ok(()) };
    let told = agents::quality::Told {
        subject: p.subject(),
        place: p.scope(),
        became: match p.state {
            State::Draft | State::Open | State::Queued => Became::Open,
            State::Merged => Became::Merged,
            State::Closed => Became::Abandoned,
        },
        taken_back: e.kind == "pull.reverted",
        sent_back: e.kind == "pull.reviewed" && e.data["verdict"] == "request_changes",
        author: p.author,
    };
    agents::quality::note(tx, told)
}

fn react(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let pull = || e.data["pull"].as_u64().unwrap_or_default();
    match e.kind.as_str() {
        "pull.created" | "pull.updated" | "pull.edited" | "pull.moved" | "pull.retargeted" | "pull.needs_work" => {
            let Some(p) = tx.get::<Pull>(&pull())? else { return Ok(()) };
            let opened = e.kind == "pull.created" || (e.kind == "pull.moved" && e.data["from"] == "draft");
            let by = tx.actor().clone();
            tell(tx, &p, (opened && p.state == State::Open).then_some(&by))
        }
        "pull.merged" => {
            let Some(p) = tx.get::<Pull>(&pull())? else { return Ok(()) };
            if let (Some(l), Some(repo)) = (&p.landed, tx.get::<Repo>(&p.repo)?) {
                code::brought::note(tx, &repo, l.before, l.commit, &p.subject())?;
            }
            Ok(())
        }
        "pull.reverted" => tickets::outside::pull_reverted(tx, &pull().to_string()),
        // Those that merge by themselves may have waited for this.
        "ticket.closed" | "ticket.unlinked" => {
            let waiting = tx.by::<Pull>("auto", &(), None, usize::MAX)?.items;
            for p in waiting.into_iter().filter(|p| !p.closes.is_empty()) {
                ::pulls::life::touched(tx, p.id)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Tells tickets where a pull request stands. Refused if its links would make work wait in a
/// circle, which refuses the change that made them.
fn tell(tx: &mut Tx, p: &Pull, opened_by: Option<&Actor>) -> Result<(), Fault> {
    let mut after = p.after.clone();
    after.extend(::pulls::ready::below(tx, p)?.map(|b| b.id));
    let new = Known {
        id: p.id.to_string(),
        scope: p.scope(),
        title: p.title.clone(),
        branch: p.from.branch.clone(),
        state: match p.state {
            State::Draft => PullState::Draft,
            State::Open => PullState::Open,
            State::Queued => PullState::Queued,
            State::Merged => PullState::Merged,
            State::Closed => PullState::Closed,
        },
        needs_work: p.needs_work,
        counts: p.links_count,
        closes: p.closes.clone(),
        after: after.iter().map(u64::to_string).collect(),
        waiting_since: None,
        merged: None,
    };
    tickets::outside::pull_changed(tx, new, opened_by)
}
