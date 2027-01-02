//! Pull requests, connected with tickets and chat. A ticket follows the pull requests that close
//! it, and a pull request waits for what those tickets wait on. Comments are messages in the
//! discussion of the pull request, wherever they were written.

use crate::objects::Product;
use ::find::think::{For, Ready};
use ::pulls::doubts::Answer;
use ::pulls::model::Version;
use ::pulls::model::{Review, Verdict};
use ::pulls::others::{Chat, InShort, Others, Wait};
use ::pulls::unattended::Risk;
use ::pulls::{Pull, State};
use agents::quality::Became;
use chat::model::Message;
use code::brought::{Included, IncludedCritical, Merged};
use code::map::{Around, Holds, How, Seen};
use code::model::{HEADS, Repo};
use kernel::*;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use tickets::context::{Asked, Beyond, Place};
use tickets::links::On;
use tickets::model::{Pull as Known, PullState, Ticket};
use tickets::ops::{Fields, UpdateIn};
use workflows::model::{Cause, Run, StartedBy};

/// What whoever begins on a ticket has to know from here (TKT-15).
pub fn beyond() -> Beyond {
    Beyond { repository, asked, told: crate::corrections::for_reader, written: crate::bridges::hears::written }
}
fn repository(v: &View, id: &str) -> Result<Option<Place>, Fault> {
    let Some(r) = v.get::<Repo>(&id.to_owned())? else { return Ok(None) };
    let closed = match v.require(&r.scope(), Level::Write) {
        Err(Fault::Refused(why)) => Some(why.message.clone()),
        other => other.map(|()| None)?,
    };
    Ok(Some(Place { name: r.name, closed }))
}
fn asked(v: &View, known: &Known) -> Result<Vec<Asked>, Fault> {
    let Some(p) = known.id.parse().ok().map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else {
        return Ok(vec![]);
    };
    let all = v.as_system("what was asked for on a change they can see, before deciding whether to read it", |v| {
        ::pulls::count::reviews(v, p.id)
    })?;
    let mut out = Vec::new();
    for r in ::pulls::count::latest(&all) {
        if r.verdict != Verdict::RequestChanges || r.answered || r.head != p.head {
            continue;
        }
        let untrusted = !v.is_trusted(&p.scope(), &r.origin)?;
        if !untrusted || v.actor().run.is_none() || v.in_untrusted_run() {
            // Read by them, so that what they do next is known to rest on it.
            v.get::<Review>(&r.key())?;
        }
        let by = v.get::<Member>(&r.by.member)?.map_or_else(|| "Someone".into(), |m| m.name);
        out.push(Asked { by, text: r.text.clone(), untrusted });
    }
    Ok(out)
}

pub fn others() -> Others {
    Others {
        waits,
        flagged,
        stands,
        unaddressed: crate::evidence::unaddressed,
        at_end: crate::last_words::on_pull,
        beside: crate::overlap::beside,
        beside_unseen: |v, p| tickets::overlap::unseen(v, &p.subject()),
        at_work: crate::last_words::at_work,
        unasked: crate::home::unasked,
        left_over: crate::left_over::of,
        given_up: crate::left_over::given_up,
        reworded: crate::left_over::reworded,
        answered,
        started_by,
        evidence: crate::evidence::lacks,
        tests: |v, p| ::evidence::stopped::in_words(v, &p.subject()),
        noted: |tx, p| ::evidence::position::note(tx, &p.subject()),
        enqueue: Some(::queue::enqueue),
        replied,
        has_unread: |v, run| {
            let all = v.as_system("only whether there is something", |v| {
                v.list::<agents::work::Session>(&(run,), None, usize::MAX)
            })?;
            Ok(all.items.iter().any(agents::work::Session::has_unread))
        },
        chat: Some(Chat { post, change }),
        outside: crate::freedom::outside,
    }
}

/// Only the first replies are looked at. Whoever wrote more themselves has not been answered by that.
fn replied(v: &View, comment: &str, member: &str) -> Result<bool, Fault> {
    const LOOK: usize = 50;
    let thread = format!("thread:{comment}");
    let Some(c) = chat::reading::line(v, &thread)? else { return Ok(false) };
    let all = v.as_system("only whether someone else wrote there", |v| {
        chat::reading::from_number(v, &thread, 1, c.last, LOOK)
    })?;
    Ok(all.iter().any(|m| m.by != member && m.deleted_by.is_none()))
}
fn post(tx: &mut Tx, to: &str, text: &str, part: Option<String>) -> Result<::pulls::comments::Posted, Fault> {
    let who = tx.actor().clone();
    let new = chat::messages::New { text: text.into(), part, ..Default::default() };
    let m = chat::messages::post::<Product>(tx, &who, to, new)?.message;
    Ok(::pulls::comments::Posted { id: m.id, by_person: !m.automatic })
}
fn change(tx: &mut Tx, message: &str, text: &str) -> Result<(), Fault> {
    let i = chat::messages::EditIn { message: message.into(), text: Some(text.into()), progress: None, reaches: None };
    chat::messages::Edit::<Product>::run(tx, i).map(|_| ())
}

/// How its evidence stands, from what is kept, so that lists do not judge it again.
pub(crate) fn stands(v: &View, p: &Pull) -> Result<Option<InShort>, Fault> {
    let kept = ::evidence::position::of(v, &p.subject())?;
    Ok(kept.map(|k| InShort { good: k.good && k.disputed == 0, summary: k.summary }))
}

const SETTLED: &str = "## Settled along the way";
/// The line of a ticket's description that says that an assumption is right.
fn confirmed(a: &Answer) -> String {
    let what = a.assumption.split_whitespace().collect::<Vec<_>>().join(" ");
    match a.criterion {
        Some(_) => format!("- Pull request {} may leave this open: {what}", a.pull),
        None => format!("- {what}"),
    }
}
/// Has a ticket say what a person said about an assumption (PR-19). What was confirmed joins its
/// description. A correction is what is wanted, so it becomes a criterion that evidence has to meet.
fn answered(tx: &mut Tx, a: &Answer) -> Result<(), Fault> {
    let t = tx.get::<Ticket>(&a.ticket.to_owned())?.ok_or_else(|| Fault::not_found("such ticket"))?;
    let (line, mut description) = (confirmed(a), t.description.clone());
    let mut criteria: Vec<String> = t.criteria.iter().map(|c| c.text.clone()).collect();
    match a.instead_of {
        Some(None) => {
            let without: Vec<&str> = description.lines().filter(|l| *l != line).collect();
            description = without.join("\n").trim_end_matches(SETTLED).trim_end().to_owned();
        }
        Some(Some(old)) if a.criterion.is_none() => criteria.retain(|c| c != old),
        _ => {}
    }
    match (a.correction, a.criterion) {
        (None, _) if description.lines().any(|l| l == line) => {}
        (None, _) if description.contains(SETTLED) => description = description.trim_end().to_owned() + "\n" + &line,
        (None, _) => description = format!("{}\n\n{SETTLED}\n\n{line}", description.trim_end()).trim().to_owned(),
        (Some(new), Some(id)) => {
            if let Some(at) = t.criteria.iter().position(|c| c.id == id) {
                criteria[at] = new.to_owned();
            }
        }
        (Some(new), None) if criteria.iter().any(|c| c == new) => {}
        (Some(new), None) => criteria.push(new.to_owned()),
    }
    let set = Fields { description: Some(description), criteria: Some(criteria), ..Fields::default() };
    let i = UpdateIn { ticket: t.id, title: None, set, clear: vec![] };
    tickets::ops::update(tx, i).map(drop)
}

/// The run that started another on purpose. One that starts because of an event was not chosen by
/// whoever caused the event, but by the people who turned its workflow on.
fn started_by(v: &View, run: &str) -> Result<Option<String>, Fault> {
    let cause = v.get::<Run>(&run.to_owned())?.map(|r| r.cause);
    let chosen =
        |c: &Cause| matches!(c.by, StartedBy::Hand | StartedBy::Workflow) || c.replays.is_some() || c.repeats.is_some();
    Ok(cause.filter(chosen).and_then(|c| c.run))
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

/// Whether a branch or tag is this actor's to move: a workbench moves only its own branch, and what
/// someone works on for a ticket is theirs.
///
/// The tickets a branch is for are those that its open pull requests close, and the one it is named
/// after, as in `k3f9a-round-prices`.
pub fn may_push(v: &View, repo: &Repo, name: &str) -> Result<(), Fault> {
    workflows::workbenches::may_move(v, &repo.scope(), name)?;
    let Some(branch) = name.strip_prefix(HEADS).filter(|b| *b != repo.default_branch) else { return Ok(()) };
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
    Merged { about, landed: crate::reach::commits }
}
fn about(v: &View, subject: &str) -> Result<Option<Included>, Fault> {
    let id = subject.strip_prefix("pull:").and_then(|id| id.parse::<u64>().ok());
    let pull = id.map(|id| v.get::<Pull>(&id)).transpose()?.flatten();
    let Some(p) = pull else { return Ok(None) };
    let mut wanted = 0;
    for t in &p.closes {
        wanted += v.get::<Ticket>(t)?.map_or(0, |t| u64::from(t.wanted));
    }
    let weight = v.get::<Version>(&(p.id, p.versions))?.and_then(|x| x.weight);
    let is_slight = weight.as_ref().is_some_and(|w| w.risk == Risk::Low);
    let because = weight.filter(|w| w.risk == Risk::High).map(|w| w.because).unwrap_or_default();
    Ok(Some(Included {
        subject: p.subject(),
        tickets: p.closes.iter().map(|t| format!("ticket:{t}")).collect(),
        wanted,
        critical: because.into_iter().map(|b| IncludedCritical { path: b.path, reason: b.reason }).collect(),
        is_slight,
        reverts: p.reverts.map(|id| format!("pull:{id}")),
        shown_as: None,
        title: p.title,
        by: p.author,
    }))
}

/// How many are open, for the list of repositories.
pub fn proposed() -> code::ops::repos::Proposed {
    code::ops::repos::Proposed(|v, repo| Ok(v.by::<Pull>("into", &(&repo.id,), None, 100)?.items.len()))
}

/// What the map of a repository says beside its code.
pub fn around() -> Around {
    let no_model = |v: &View| (v.service::<Ready>()?.0)(v, For::Descriptions);
    Around { holds, seen, no_model }
}
fn holds(v: &View, repo: &Repo) -> Result<Vec<Holds>, Fault> {
    let all = ::evidence::glance::always(v, &repo.id)?.into_iter();
    let one = |a: ::evidence::glance::Always| Holds {
        claim: format!("claim:{}", a.id),
        text: a.text,
        state: a.state.into(),
        good: a.good,
        paths: a.paths,
    };
    Ok(all.map(one).collect())
}
/// A person did it themselves, and no program for them.
fn by_person(v: &View, by: &Author) -> Result<bool, Fault> {
    let is_person = v.get::<Member>(&by.member)?.is_some_and(|m| !m.is_agent());
    Ok(is_person && by.client.is_none() && by.run.is_none())
}
/// The reviews that people gave themselves, with the files of each pull request.
fn seen(v: &View, repo: &Repo) -> Result<Vec<Seen>, Fault> {
    const MOST: usize = 500;
    let mut out = Vec::new();
    for p in v.by::<Pull>("repo", &(&repo.id,), None, MOST)?.items {
        let reviews = v.list::<Review>(&(p.id,), None, usize::MAX)?.items;
        let mut last: BTreeMap<How, Review> = BTreeMap::new();
        for r in reviews {
            if !by_person(v, &r.by)? {
                continue;
            }
            last.insert(if r.verdict == Verdict::Approve { How::Approved } else { How::Reviewed }, r);
        }
        if last.is_empty() {
            continue;
        }
        let paths = match &p.landed {
            Some(l) => ::pulls::change::changed(&repo.reader(v)?, Some(l.before), l.commit),
            None => ::pulls::change::paths(v, &p),
        };
        let paths = match paths {
            // Its commits are not there any more, so nobody can say what it was about.
            Err(Fault::Refused(_)) => continue,
            other => other?,
        };
        let one = |(how, r): (How, Review)| Seen {
            paths: paths.clone(),
            how,
            at: r.at,
            by: r.by.member,
            subject: p.subject(),
        };
        out.extend(last.into_iter().map(one));
    }
    Ok(out)
}

pub fn connect(r: Registry) -> Registry {
    r.reaction(react).reaction(count).reaction(flags)
}

/// The flags on the work behind a pull request that keep this version from merging (FAC-30).
pub(crate) fn flagged(v: &View, p: &Pull) -> Result<Vec<String>, Fault> {
    let known = p.author.run.iter().chain(p.contributors.iter().filter_map(|c| c.run.as_ref())).cloned();
    let runs = agents::flags::runs_on(v, &p.subject(), known)?;
    agents::flags::holding(v, &runs, &p.subject(), &p.head.to_string())
}
/// Every version of a pull request, by its last commit.
pub fn versions(v: &View, subject: &str) -> Result<Vec<String>, Fault> {
    let Some(id) = subject.strip_prefix("pull:").and_then(|id| id.parse::<u64>().ok()) else { return Ok(vec![]) };
    let all = v.list::<::pulls::model::Version>(&(id,), None, usize::MAX)?.items;
    Ok(all.into_iter().map(|x| x.head.to_string()).collect())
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
    workflows::deploy::look_again(tx)?;
    let mut pulls = std::collections::BTreeSet::new();
    for f in about {
        let known = agents::flags::reaches(tx, &f.runs)?;
        let known = known.iter().chain(&f.on);
        pulls.extend(known.filter_map(|s| s.strip_prefix("pull:")?.parse::<u64>().ok()));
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

fn hold_if_reworded(tx: &mut Tx, pull: u64) -> Result<(), Fault> {
    let queued = queue::line::entry_of(tx, pull)?.map(|q| q.by);
    ::pulls::life::hold_if_reworded(tx, pull, queued.as_ref())
}
fn react(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let pull = || e.data["pull"].as_u64().unwrap_or_default();
    match e.kind.as_str() {
        "pull.created" | "pull.updated" | "pull.edited" | "pull.moved" | "pull.retargeted" | "pull.needs_work" => {
            let Some(p) = tx.get::<Pull>(&pull())? else { return Ok(()) };
            let opened = e.kind == "pull.created" || (e.kind == "pull.moved" && e.data["from"] == "draft");
            let by = tx.actor().clone();
            if p.state.is_finished() {
                let why = if p.state == State::Merged {
                    "Its pull request was merged."
                } else {
                    "Its pull request was closed."
                };
                workflows::doors::over(tx, &p.subject(), why)?;
            }
            tell(tx, &p, (opened && p.state == State::Open).then_some(&by))?;
            // It may close another ticket now.
            if e.kind == "pull.edited" {
                tx.as_system("whoever edits it need not be who has it merge", |tx| hold_if_reworded(tx, p.id))?;
            }
            // Those that go into its branch build on it from now on, and wait for it.
            if e.kind == "pull.created" || (e.kind == "pull.moved" && e.data["from"] == "closed") {
                for up in ::pulls::stack::above(tx, &p)? {
                    tell(tx, &up, None)?;
                }
            }
            Ok(())
        }
        "pull.reviewed" if e.data["verdict"] == "request_changes" => {
            let Some(p) = tx.get::<Pull>(&pull())? else { return Ok(()) };
            for up in ::pulls::stack::all_above(tx, &p)? {
                crate::overlap::whoever_makes(tx, &up, crate::overlap::BELOW)?;
            }
            Ok(())
        }
        "message.posted" => {
            let word = |k: &str| e.data[k].as_str().unwrap_or_default().to_owned();
            let to = word("conversation").strip_prefix("pull:").and_then(|n| n.parse().ok());
            let (Some(to), Some(m)) = (to, tx.by::<Message>("id", &(word("message"),), None, 1)?.items.pop()) else {
                return Ok(());
            };
            let by = m.author();
            ::pulls::comments::heard(tx, to, &m.id, by, !m.automatic, m.origin)
        }
        "message.deleted" => ::pulls::comments::gone(tx, e.data["message"].as_str().unwrap_or_default()),
        "pull.merged" => {
            let Some(p) = tx.get::<Pull>(&pull())? else { return Ok(()) };
            if let (Some(l), Some(repo)) = (&p.landed, tx.get::<Repo>(&p.repo)?) {
                code::brought::note(tx, &repo, l.before, l.commit, &p.subject())?;
            }
            Ok(())
        }
        // What a ticket asks for is claimed by the pull requests that close it, and has to be what a person wants.
        "ticket.changed" | "ticket.agreed" => {
            let has = |f: &str| e.data["fields"].as_array().is_some_and(|all| all.contains(&json!(f)));
            let (agreed, claims) = (e.kind == "ticket.agreed", has("criteria"));
            if !agreed && !tickets::ops::ASKS.iter().any(|f| has(f)) {
                return Ok(());
            }
            let ticket = e.data["ticket"].as_str().unwrap_or_default().to_owned();
            tx.as_system("who edits a ticket need not see its pull requests", |tx| {
                for p in tx.by::<Known>("closes", &(ticket,), None, usize::MAX)?.items {
                    let Ok(id) = p.id.parse() else { continue };
                    let waits = tx.get::<Pull>(&id)?.is_some_and(|p| p.state == State::Queued || p.auto.is_some());
                    hold_if_reworded(tx, id)?;
                    if claims || agreed || waits {
                        ::pulls::life::touched(tx, id)?;
                    }
                }
                Ok(())
            })
        }
        "pull.reverted" => tickets::outside::pull_reverted(tx, &pull().to_string()),
        // What was stopped with its goal does not go into the code behind anyone's back (PLAN-16).
        "direction.carried_out" if e.data["work"] == "stop" => {
            let ticket = e.data["ticket"].as_str().unwrap_or_default().to_owned();
            tx.as_system("a person who may stop the work agreed to it", |tx| {
                for p in tx.by::<Known>("closes", &(ticket,), None, usize::MAX)?.items {
                    if let Ok(id) = p.id.parse() {
                        ::pulls::life::hold_back(tx, id, "Work on its ticket was stopped.")?;
                    }
                }
                Ok(())
            })
        }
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
        given_back_at: None,
        merged: None,
    };
    let mut told: BTreeSet<String> =
        tx.get::<Known>(&new.id)?.map(|k| k.closes).unwrap_or_default().into_iter().collect();
    told.extend(new.closes.iter().cloned());
    tickets::outside::pull_changed(tx, new, opened_by)?;
    tx.as_system("which tickets hear of its evidence is not the choice of whoever changed it", |tx| {
        ::evidence::standing::moved(tx, &p.repo, &p.subject(), p.state == State::Merged, told)
    })
}
