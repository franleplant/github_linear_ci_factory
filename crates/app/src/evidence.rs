//! Evidence, connected to code, pull requests, tickets and runs.

use ::agents::owed::Unproven;
use ::evidence::format::{Ended, Exit, Format, printed};
use ::evidence::intake::Produced;
use ::evidence::links::{
    Affected, Behind, Change, Counting, Criterion, Demand, Does, Links, Marked, Named, Repository, Since, Stage, Wrote,
};
use ::evidence::model::{Made, Said, Strength};
use ::evidence::{standing, uses};
use ::pulls::Pull;
use ::pulls::comments::SayIn;
use ::pulls::doubts::{Criterion as Left, Unaddressed};
use ::pulls::others::{About, Evidence as Shown, Unmet};
use ::queue::model::Testing;
use code::model::{ChangeKind, HEADS, Ref, Repo, Rule};
use code::ops::releases::{GetRelease, WhichRelease};
use code::ops::repos::{List, ListIn};
use files::store::{Files, Kept};
use kernel::*;
use objects::{Mode, Oid, Source, diff};
use std::collections::BTreeMap;
use tickets::model::Ticket;
use tickets::ops::{CreateIn, Fields};
use workflows::definition::Trigger;
use workflows::engine::{self, Doing};
use workflows::kept::Artifact;
use workflows::model::{Contents, Run, Status, Workflow};
use workflows::ops::{Repeat, RepeatIn};
use workflows::results::{Aside, Case, TestOutcome, Unsteady, unreported};
use workflows::{deploy, doors};

pub fn links() -> Links {
    Links {
        repository,
        repositories: |v, after| {
            let page = List::run(v, ListIn { after, doing: false })?;
            let items = page.items.into_iter().map(|r| Named { id: r.repo.id, name: r.repo.name }).collect();
            Ok(kernel::tx::Page { items, next: page.next })
        },
        title: |v, on| Ok(pull(on).map(|id| v.get::<Pull>(&id)).transpose()?.flatten().map(|p| p.title)),
        code: |v, repo| Ok(Box::new(code::packs::Reader::open(v, repo)?)),
        resolve,
        change,
        open,
        merged,
        behind,
        since,
        later: |v, c, paths| {
            let Some(p) = pull(&c.subject).map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else {
                return Ok(vec![]);
            };
            Ok(::pulls::revert::later(v, &p, paths)?.iter().map(Pull::subject).collect())
        },
        open_on: |v, c, paths| {
            let Some(p) = pull(&c.subject).map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else {
                return Ok(vec![]);
            };
            let mut found = std::collections::BTreeSet::new();
            for path in paths {
                for u in v.by::<tickets::overlap::Underway>("file", &(&p.repo, path), None, 50)?.items {
                    found.extend(pull(&u.id));
                }
            }
            let mut on_it = Vec::new();
            for id in found {
                if let Some(o) = v.get::<Pull>(&id)?
                    && ::pulls::revert::has_in_it(v, &o, &p)?
                {
                    on_it.push(o.subject());
                }
            }
            Ok(on_it)
        },
        addressing: |v, ticket| {
            let all = v.by::<tickets::model::Pull>("closes", &(ticket,), None, usize::MAX)?.items;
            let all = all.into_iter().filter(|p| p.counts && p.state != tickets::model::PullState::Closed);
            Ok(all.map(|p| format!("pull:{}", p.id)).collect())
        },
        counting,
        landed: |v, repo, c| {
            let found = v.by::<Pull>("landed", &(repo, c.to_string()), None, 1)?.items;
            Ok(found.first().map(Pull::subject))
        },
        criteria,
        criterion,
        set_aside: |v, repo| {
            let place = Scope::repo(repo);
            let all = v.by::<Unsteady>("place", &(&place.0,), None, usize::MAX)?.items;
            let now = |u: Unsteady| u.aside.filter(|a| a.until > v.now()).map(|a| (u.test, a));
            // It takes write access to set one aside, so its reason can be relied on.
            let origin = |why: &str| Origin { hash: kernel::log::sha256_hex(why.as_bytes()), untrusted: None };
            let said = |a: Aside| Said { by: a.by, at: a.at, origin: origin(&a.reason), why: a.reason };
            Ok(all.into_iter().filter_map(now).map(|(test, a)| (test, said(a))).collect())
        },
        demands,
        marked,
        owners,
        services,
        touched: |tx, on| pull(on).map_or(Ok(()), |id| ::pulls::life::touched(tx, id)),
        wrote,
        say: |tx, on, text| {
            let pull = pull(on).ok_or_else(|| Fault::not_found("pull request to ask on"))?;
            ::pulls::comments::Say::run(tx, SayIn { pull, text, on: None, suggestion: None, topic: None }).map(|_| ())
        },
        supported: |tx, ticket, criterion, supported, accepted| {
            tickets::outside::support_changed(tx, ticket, criterion, supported, accepted)
        },
        ticket,
        repeats_in_queue,
        without,
        repeat: |tx, run, _| {
            Ok(Repeat::run(tx, RepeatIn { run: run.to_owned(), from_failed: false, changed: false })?.id)
        },
    }
}

/// How many commits back one looks for who wrote a line.
const BACK: usize = 5000;
fn wrote(v: &View, c: &Change, at: Oid, path: &str, line: u32) -> Result<Option<Wrote>, Fault> {
    let s = code::packs::Reader::open(v, &c.repo)?;
    let damaged = code::packs::fault;
    let pieces = objects::blame::blame(&s, at, path, BACK).map_err(damaged)?.unwrap_or_default();
    let n = line.saturating_sub(1);
    let Some(commit) = pieces.iter().find(|p| p.start <= n && n < p.start + p.count).and_then(|p| p.commit) else {
        return Ok(None);
    };
    let base: Vec<Oid> = c.base.into_iter().collect();
    let new = objects::walk::log(&s, &[c.head], &base, 0, BACK).map_err(damaged)?;
    let here = new.iter().any(|(id, _)| *id == commit);
    let brought = if here {
        pull(&c.subject)
    } else {
        v.get::<code::brought::Brought>(&(c.repo.clone(), commit.to_string()))?.and_then(|b| pull(&b.by))
    };
    let by = brought.map(|id| v.get::<Pull>(&id)).transpose()?.flatten();
    let mut approved_by = Vec::new();
    if let Some(p) = &by {
        let all = ::pulls::count::reviews(v, p.id)?;
        for r in ::pulls::count::latest(&all) {
            let is_person = v.get::<Member>(&r.by.member)?.is_some_and(|m| m.kind == MemberKind::Person);
            if r.verdict == ::pulls::model::Verdict::Approve && is_person && r.by.run.is_none() {
                approved_by.push(r.by.clone());
            }
        }
    }
    let name = s.commit(commit).map_err(damaged)?.author.name;
    Ok(Some(Wrote {
        commit: commit.to_string(),
        name,
        here,
        change: by.as_ref().map(Pull::subject),
        title: by.as_ref().map(|p| p.title.clone()),
        by: by.map(|p| p.author),
        approved_by,
    }))
}

fn tip(v: &View, repo: &Repo, branch: &str) -> Result<Option<Oid>, Fault> {
    Ok(v.get::<Ref>(&(repo.id.clone(), format!("{HEADS}{branch}")))?.map(|r| r.target()))
}
fn repository(v: &View, which: &str) -> Result<Repository, Fault> {
    let r = code::ops::find(v, which)?;
    Ok(Repository { head: tip(v, &r, &r.default_branch)?, id: r.id, name: r.name, default_branch: r.default_branch })
}
fn resolve(v: &View, repo: &str, name: &str) -> Result<Oid, Fault> {
    let repo = code::ops::find(v, repo)?;
    if let Some(c) = tip(v, &repo, name)? {
        return Ok(c);
    }
    let reader = repo.reader(v)?;
    let mut found = match v.get::<Ref>(&(repo.id.clone(), format!("{}{name}", code::model::TAGS)))? {
        Some(t) => Some(t.target()),
        None if name.len() >= 7 && name.bytes().all(|b| b.is_ascii_hexdigit()) => {
            let all = reader.starting(&name.to_lowercase(), 2)?;
            // Two that begin the same way are nobody's guess to make.
            all.first().copied().filter(|_| all.len() == 1)
        }
        None => None,
    };
    // A tag can stand for another one before it comes to a commit.
    for _ in 0..10 {
        let Some(id) = found else { break };
        match reader.kind(id)? {
            Some(objects::Kind::Commit) => return Ok(id),
            Some(objects::Kind::Tag) => {
                found = Some(reader.need(id).and_then(|o| o.tag()).map_err(code::packs::fault)?.target);
            }
            _ => break,
        }
    }
    Err(Fault::not_found("such commit, branch or tag"))
}

fn pull(on: &str) -> Option<u64> {
    on.strip_prefix("pull:")?.parse().ok()
}
/// A pull request as evidence sees it. Its own version is its last commit.
fn change(v: &View, on: &str) -> Result<Option<Change>, Fault> {
    let Some(p) = pull(on).map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else { return Ok(None) };
    let about = p.landed.as_ref().and_then(|l| l.tested).map_or(About::Merge, About::Tested);
    of(v, &p, about).map(Some)
}
fn of(v: &View, p: &Pull, about: About) -> Result<Change, Fault> {
    let mut producers: Vec<String> = p.contributors.iter().map(|c| c.member.clone()).collect();
    producers.push(p.author.member.clone());
    producers.sort();
    producers.dedup();
    // Once it merged, the target branch has it, and the two no longer part anywhere.
    let tried = match &p.landed {
        Some(_) => p.trial.clone(),
        None => ::pulls::change::trial(v, p)?,
    };
    // One that merged in another service, before it came here, was never tried here.
    let base = match &tried {
        Some(t) => t.base,
        None => v.get::<::pulls::model::Version>(&(p.id, p.versions))?.and_then(|x| x.base),
    };
    Ok(Change {
        subject: p.subject(),
        repo: p.repo.clone(),
        base,
        head: p.head,
        target: p.landed.as_ref().map(|l| l.before).or(tried.as_ref().map(|t| t.onto)),
        together: match about {
            About::Tested(c) => Some(c),
            _ => tried.and_then(|t| t.commit),
        },
        stage: match about {
            About::Merge => Stage::Proposed,
            About::Queue => Stage::Entering,
            About::Tested(_) => Stage::Tested,
        },
        producers,
        open: !p.state.is_finished(),
    })
}
fn since(v: &View, c: &Change) -> Result<Since, Fault> {
    let Some(p) = pull(&c.subject).map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else {
        return Ok(Since::Waiting(vec![]));
    };
    let Some(l) = &p.landed else {
        let above = ::pulls::stack::above(v, &p)?.into_iter().filter(|a| !a.state.is_finished());
        return Ok(Since::Waiting(above.map(|a| a.subject()).collect()));
    };
    let repo = code::ops::find(v, &p.repo)?;
    Ok(tip(v, &repo, &p.into)?.map_or(Since::Unknown, |tip| Since::Merged { landed: l.commit, tip }))
}
/// Each of these can bring pull requests that the reader has no access to. Those stay out.
fn behind(v: &View, of: &str) -> Result<Option<Behind>, Fault> {
    let (runs, all) = match of.split_once(':') {
        Some(("deployment", id)) => {
            let d = deploy::Get::run(v, deploy::WhichDeployment { deployment: id.into() })?;
            let runs = std::iter::once(d.deployment.run).chain(d.deployment.runs.into_iter().map(|r| r.run));
            (runs.collect(), d.brings.into_iter().map(|b| b.pull).collect())
        }
        Some(("preview", id)) => {
            let d = doors::Get::run(v, doors::WhichDoor { preview: id.into() })?;
            (vec![d.from], vec![d.about])
        }
        Some(("release", id)) => {
            let (repo, release) = id.split_once('/').ok_or_else(|| Fault::not_found("such release"))?;
            let which = WhichRelease { repo: repo.into(), release: release.into() };
            (vec![], GetRelease::run(v, which)?.pulls.into_iter().map(|p| p.subject).collect::<Vec<_>>())
        }
        _ => return Ok(None),
    };
    let mut changes = Vec::new();
    for on in all {
        if let Some(id) = pull(&on)
            && v.get::<Pull>(&id)?.is_some()
        {
            changes.push(on);
        }
    }
    Ok(Some(Behind { runs, changes }))
}
fn open(v: &View, repo: &str) -> Result<Vec<String>, Fault> {
    let all = v.by::<Pull>("repo", &(repo, false), None, usize::MAX)?.items;
    Ok(all.iter().map(Pull::subject).collect())
}
fn merged(v: &View, repo: &str, most: usize) -> Result<Vec<String>, Fault> {
    const WEEK: u64 = 7 * 24 * 3_600_000;
    let all = v.by::<Pull>("repo", &(repo, true), None, most)?.items;
    let lately = |p: &&Pull| p.landed.as_ref().is_some_and(|l| l.at + WEEK > v.now());
    Ok(all.iter().filter(lately).map(Pull::subject).collect())
}
/// What keeps a pull request from merging, as far as evidence goes.
pub fn lacks(v: &View, p: &Pull, rules: &[Rule], about: About) -> Result<Shown, Fault> {
    // A policy for merging without a person asks for evidence too, and is no rule of the branch.
    let repo = code::ops::find(v, &p.repo)?;
    let of_branch: Vec<String> = code::gate::rules_for(v, &repo, &p.into)?.into_iter().map(|r| r.id).collect();
    let more: Vec<Demand> = rules.iter().filter(|r| !of_branch.contains(&r.id)).flat_map(demanded).collect();
    // Nobody looks at it again before it merges.
    let unattended = p.auto.is_some() || !more.is_empty();
    let found = ::evidence::policy::lacks(v, &of(v, p, about)?, unattended, more)?;
    // What holds for every change is said with the first rule that can refuse a merge.
    let first = rules.iter().find(|r| !r.rule.report_only).map(|r| r.id.clone());
    let mut unmet: BTreeMap<String, Vec<Unmet>> = BTreeMap::new();
    for l in found.missing {
        let Some(rule) = l.rule.or_else(|| first.clone()) else { continue };
        unmet.entry(rule).or_default().push(Unmet { text: l.text, resolve: l.resolve, needs_person: l.needs_person });
    }
    Ok(Shown { unmet, shown: found.shown })
}

fn criteria(v: &View, on: &str) -> Result<Vec<Criterion>, Fault> {
    let Some(p) = pull(on).map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else { return Ok(vec![]) };
    let mut out = Vec::new();
    for id in p.closes.iter().filter(|_| p.links_count) {
        out.extend(v.get::<Ticket>(id)?.into_iter().flat_map(asks));
    }
    Ok(out)
}
/// Criteria of its tickets that nobody linked any check to, nor disputed (PR-19).
pub fn unaddressed(v: &View, p: &Pull) -> Result<Vec<Unaddressed>, Fault> {
    let mut found = Vec::new();
    for c in criteria(v, &p.subject())? {
        if !::evidence::claims::is_addressed(v, &p.repo, &c.ticket, &c.id)? {
            let claim = format!("{}-{}", c.ticket, c.id);
            found.push(Unaddressed { about: Left { ticket: c.ticket, criterion: c.id }, text: c.text, claim });
        }
    }
    Ok(found)
}
fn asks(t: Ticket) -> Vec<Criterion> {
    t.criteria.into_iter().map(|c| Criterion { ticket: t.id.clone(), id: c.id, text: c.text }).collect()
}
fn counting(v: &View, ticket: &str) -> Result<Option<Counting>, Fault> {
    let Some(t) = v.get::<Ticket>(&ticket.to_owned())?.filter(|t| !t.category.is_closed()) else { return Ok(None) };
    let all = v.by::<tickets::model::Pull>("closes", &(ticket,), None, usize::MAX)?.items;
    // What merged before the ticket was reopened did not do what is still wanted.
    let counts = all.into_iter().filter(|p| match p.state {
        tickets::model::PullState::Closed => false,
        tickets::model::PullState::Merged => p.merged.is_some_and(|m| m > t.reopened),
        _ => true,
    });
    let changes = counts.filter(|p| p.counts).map(|p| format!("pull:{}", p.id)).collect();
    Ok(Some(Counting { criteria: asks(t), changes }))
}
fn criterion(v: &View, ticket: &str, id: &str) -> Result<Option<String>, Fault> {
    let t = v.get::<Ticket>(&ticket.to_owned())?;
    Ok(t.and_then(|t| t.criteria.into_iter().find(|c| c.id == id)).map(|c| c.text))
}

fn strength(s: code::model::Strength) -> Strength {
    use code::model::Strength as S;
    match s {
        S::Proved => Strength::Proved,
        S::CheckedWithinLimits => Strength::CheckedWithinLimits,
        S::Tested => Strength::Tested,
        S::Demonstrated => Strength::Demonstrated,
        S::Reviewed => Strength::Reviewed,
        S::Asserted => Strength::Asserted,
    }
}
fn demands(v: &View, c: &Change) -> Result<Vec<Demand>, Fault> {
    if c.subject.starts_with("repo:") {
        return Ok(vec![]);
    }
    let repo = code::ops::find(v, &c.repo)?;
    // The branch it goes into asks, and that need not be the main one.
    let pulled = pull(&c.subject).map(|id| v.get::<Pull>(&id)).transpose()?.flatten();
    let into = pulled.map_or_else(|| repo.default_branch.clone(), |p| p.into);
    let rules = code::gate::rules_for(v, &repo, &into)?;
    Ok(rules.iter().filter(|r| !r.rule.report_only).flat_map(demanded).collect())
}
fn demanded(r: &Rule) -> Vec<Demand> {
    let one = |d: &code::model::EvidenceDemand| Demand {
        rule: r.id.clone(),
        paths: d.paths.clone(),
        kinds: d.kinds.iter().copied().map(does).collect(),
        at_least: strength(d.at_least),
        before_and_after: d.before_and_after,
    };
    r.rule.evidence.iter().map(one).collect()
}
fn does(k: ChangeKind) -> Does {
    match k {
        ChangeKind::PublicInterface => Does::PublicInterface,
        ChangeKind::StoredData => Does::StoredData,
        ChangeKind::Permissions => Does::Permissions,
        ChangeKind::Dependencies => Does::Dependencies,
        ChangeKind::Configuration => Does::Configuration,
        ChangeKind::Cost => Does::Cost,
        ChangeKind::CriticalCode => Does::CriticalCode,
    }
}
/// By the marks on the branch it goes into, since a change must not decide this about itself.
fn marked(v: &View, c: &Change) -> Result<Vec<Marked>, Fault> {
    let Some(target) = c.target else { return Ok(vec![]) };
    let s = code::packs::Reader::open(v, &c.repo)?;
    let marks = code::critical::read(&s, target)?;
    if marks.marks.is_empty() {
        return Ok(vec![]);
    }
    let tree = |c: Oid| s.commit(c).map(|c| c.tree).map_err(code::packs::fault);
    let changes = diff::trees(&s, c.base.map(tree).transpose()?, Some(tree(c.head)?));
    let changes = changes.and_then(|all| diff::with_moves(&s, all)).map_err(code::packs::fault)?;
    let mut out = Vec::new();
    for m in marks.touched(&s, &changes)? {
        let now = changes.iter().find(|c| c.path == m.path).and_then(|c| c.after);
        let left = match now {
            Some((Mode::File | Mode::Executable, id)) => {
                marks.places(&s, &m.path, &s.blob(id).map_err(code::packs::fault)?)?.contains(&m)
            }
            other => other.is_some(),
        };
        let lines = m.lines.map(|l| (l.from, l.to));
        out.push(Marked { path: m.path, name: m.symbol, lines, gone: !left, why: m.reason });
    }
    Ok(out)
}
fn owners(v: &View, c: &Change, paths: &[String]) -> Result<Vec<Affected>, Fault> {
    let Some(target) = c.target else { return Ok(vec![]) };
    let s = code::packs::Reader::open(v, &c.repo)?;
    let tree = s.commit(target).map_err(code::packs::fault)?.tree;
    let mut out = Vec::new();
    for (who, files) in code::owners::read(v, &s, tree)?.split(paths.iter().map(String::as_str)) {
        let name = v.as_system("names in a file that the reader can read", |v| {
            Ok(match &who {
                Subject::Member(m) => v.get::<Member>(m)?.map(|m| m.name),
                Subject::Team(t) => v.get::<Place>(&Scope::team(t).0)?.map(|p| p.name),
            })
        })?;
        let Some(name) = name else { continue };
        let mut files = files.into_iter();
        let first = files.next().unwrap_or_default();
        let why = match files.len() {
            0 => format!("Owns {first}"),
            1 => format!("Owns {first} and 1 more path that this changes"),
            n => format!("Owns {first} and {n} more paths that this changes"),
        };
        let (kind, id) = who.parts();
        out.push(Affected { place: format!("{kind}:{id}"), name, why });
    }
    Ok(out)
}
/// Where code of this repository is live now, as far as the reader may see it. Words about the code
/// do not change what runs.
fn services(v: &View, c: &Change, paths: &[String]) -> Result<Vec<Affected>, Fault> {
    let is_words = |p: &String| p.starts_with("docs/") || p.ends_with(".md");
    if paths.iter().all(is_words) {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    for t in v.list::<deploy::Target>(&(), None, usize::MAX)?.items {
        let live = t.live.as_ref().map(|d| v.get::<deploy::Deployment>(d)).transpose()?.flatten();
        let Some(live) = live.filter(|d| d.contents.repo == c.repo) else { continue };
        out.push(Affected {
            place: format!("deployment:{}", live.id),
            name: t.name,
            why: format!("Runs this repository's code, from {}", live.name),
        });
    }
    Ok(out)
}
fn ticket(tx: &mut Tx, team: &str, repo: &str, title: &str, text: &str) -> Result<String, Fault> {
    let set = Fields {
        description: Some(text.into()),
        kind: Some("bug".into()),
        repositories: Some(vec![repo.into()]),
        ..Fields::default()
    };
    let i: CreateIn = serde_json::from_value(serde_json::json!({ "team": team, "title": title }))?;
    Ok(tickets::ops::create(tx, CreateIn { set, ..i }, false)?.id)
}

/// Whether the merge queue has a step of a run done again on what it tests: its workflow, or one
/// that led to it, starts when the queue has something to test. Conditions of the workflow are not
/// looked at, because they depend on a version that does not exist yet.
fn repeats_in_queue(v: &View, run: &str, step: &str) -> Result<bool, Fault> {
    let mut next = Some(run.to_owned());
    let mut has_step = false;
    // Chains of runs are bounded (WF-13).
    while let Some(r) = next.map(|id| v.get::<Run>(&id)).transpose()?.flatten() {
        let Some(w) = v.get::<Workflow>(&r.workflow)?.filter(|w| w.status == Status::On) else { return Ok(false) };
        let d = engine::version(v, &w.id, w.version)?.definition;
        has_step |= d.steps.iter().any(|s| s.id == step);
        if !has_step {
            return Ok(false);
        }
        let place = r.contents.as_ref().map(|c| Scope::repo(&c.repo));
        let starts = |t: &Trigger| {
            t.event.as_deref() == Some(Testing::KIND) && Some(t.place.as_ref().unwrap_or(&w.place)) == place.as_ref()
        };
        if d.on.iter().any(starts) {
            return Ok(true);
        }
        next = r.cause.run;
    }
    Ok(false)
}

/// The code from before a change, with the change's tests, and the step that ran them on it.
fn without(tx: &mut Tx, c: &Change, run: &str, step: &str) -> Result<String, Fault> {
    let gone = || Fault::not_found("such repository, run or pull request");
    let r = tx.get::<Repo>(&c.repo)?.ok_or_else(gone)?;
    let past = tx.get::<Run>(&run.to_owned())?.ok_or_else(gone)?;
    let number = c.subject.strip_prefix("pull:").and_then(|n| n.parse::<u64>().ok()).ok_or_else(gone)?;
    let p = tx.get::<Pull>(&number)?.ok_or_else(gone)?;
    let base = c.base.ok_or_else(gone)?;
    let from = r.reader(tx)?;
    let (was, is) =
        (from.commit(base).map_err(code::packs::fault)?.tree, from.commit(c.head).map_err(code::packs::fault)?.tree);
    let files = objects::diff::trees(&from, Some(was), Some(is)).map_err(code::packs::fault)?;
    let (tree, mut made) =
        objects::edit::tree(&from, is, &::evidence::without::edits(&files)).map_err(code::packs::fault)?;
    let commit = ::pulls::change::without(tx, &r, &p, base, tree, &mut made)?;
    let w = tx.get::<Workflow>(&past.workflow)?.ok_or_else(gone)?;
    let contents = Contents { commit: commit.to_string(), ..past.contents.clone().ok_or_else(gone)? };
    Ok(workflows::trial::on_other_code(tx, &w, &past, step, contents)?.id)
}

pub fn connect(r: Registry) -> Registry {
    r.reaction(react)
}
/// What a step kept and said how to read becomes evidence about the version it ran on, in the same
/// commit that ends the step.
fn step_ended(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let text = |f: &str| e.data[f].as_str().unwrap_or_default();
    let exit = match text("state") {
        "succeeded" => Exit::Success,
        "failed" => Exit::Failure,
        _ => return Ok(()),
    };
    let doing = Doing::load(tx, text("run"))?;
    // A trial shows what a workflow would do, and says nothing about the code. But it may be there to
    // find out what the tests of a change say without it.
    let tries = doing.run.trial.is_some();
    let item = e.data["item"].as_u64().unwrap_or(0);
    let Some(i) = doing.steps.iter().position(|s| s.id == text("step") && s.item == item) else { return Ok(()) };
    let s = &doing.steps[i];
    let step = doing.step(i)?;
    // The runner gives such a command only the files it names. What other steps made comes from
    // other files, so that is left out here.
    let others = !step.take.is_empty()
        || step.each.is_some()
        || step.env.values().any(|v| serde_json::to_string(v).is_ok_and(|v| v.contains("steps.")));
    let inputs = Some(step.reuse.clone()).filter(|r| !r.is_empty() && !others);
    let (run, kept, attempt) = match &s.reused_from {
        None => {
            let kept = tx.list::<Artifact>(&(&s.run, s.at, s.item), None, usize::MAX)?.items;
            (s.run.clone(), kept, s.attempt)
        }
        // What this step depends on is as it was then, so what was found then holds here (CI-4).
        Some(from) => {
            let of_then = tx.get::<Run>(from)?.and_then(|r| r.contents);
            if inputs.is_some() || of_then == doing.run.contents {
                return Ok(());
            }
            let theirs = tx.list::<Artifact>(&(from,), None, usize::MAX)?.items;
            let kept: Vec<_> = theirs.into_iter().filter(|a| a.step == s.id && a.item == s.item).collect();
            let last = kept.iter().map(|a| a.attempt).max().unwrap_or_default();
            (from.clone(), kept, last)
        }
    };
    let kept: Vec<_> = kept.into_iter().filter(|a| a.attempt == attempt && a.format.is_some()).collect();
    if tries {
        let all: Vec<_> = together(&kept).into_iter().map(|(format, _, files)| (format, files)).collect();
        let printed = unreported(tx, &doing, i)?.map(|log| printed::read(&log, exit)).unwrap_or_default();
        return ::evidence::without::ended(tx, &doing.run.id, &s.id, exit, &all, &printed);
    }
    let Some(on) = &doing.run.contents else { return Ok(()) };
    let Ok(commit) = on.commit.parse::<Oid>() else { return Ok(()) };
    if code::packs::Reader::open(tx, &on.repo)?.commit(commit).is_err() {
        return Ok(());
    }
    let kept = together(&kept).into_iter().map(|(format, model, files)| (format, model, files, None));
    // Without a report, what the test programs printed says what they did.
    let log = match &s.reused_from {
        None => unreported(tx, &doing, i)?,
        Some(from) => {
            let then = Doing::load(tx, from)?;
            let at = then.steps.iter().position(|o| o.id == s.id && o.item == s.item);
            at.map(|i| unreported(tx, &then, i)).transpose()?.flatten()
        }
    };
    let mut said = Vec::new();
    if let Some(log) = log {
        let reports = printed::read(&log, exit);
        if !reports.is_empty() {
            let file = ("log.txt".to_owned(), tx.service::<Files>()?.put(&mut log.as_bytes())?);
            said.extend(reports.into_iter().map(|r| (Format::Junit, false, vec![file.clone()], Some(r))));
        }
    }
    for (format, model, files, printed) in kept.chain(said) {
        ::evidence::intake::produced(
            tx,
            Produced {
                repo: on.repo.clone(),
                commit,
                made: Made {
                    run: run.clone(),
                    step: s.id.clone(),
                    command: step.run.clone().unwrap_or_default(),
                    environment: step.image.clone(),
                    model,
                    retry: attempt > 1,
                },
                inputs: inputs.clone(),
                format,
                printed,
                exit,
                files,
                by: Author { member: doing.workflow.owner.clone(), client: None, run: Some(run.clone()) },
            },
        )?;
    }
    Ok(())
}
/// The same for the results of a run, which name a test as `cart > adds a line`.
pub fn cases(log: &str) -> Vec<Case> {
    let mut out = Vec::new();
    // Whether the command failed for another reason is not for the tests to say.
    for r in printed::read(log, Exit::Unknown) {
        for i in &r.items {
            let outcome = match i.ended {
                Ended::Passed => TestOutcome::Passed,
                Ended::Failed if i.limits.is_empty() || printed::is_only_whole(i, &r.items) => TestOutcome::Failed,
                Ended::Undecided if !i.assumes.is_empty() => TestOutcome::Skipped,
                _ => continue,
            };
            let first = i.name.split("::").next().filter(|f| f.contains('.') && !f.contains(' '));
            out.push(Case {
                test: i.name.replace("::", " > "),
                file: i.place.as_ref().map(|p| p.path.clone()).or_else(|| first.map(str::to_owned)),
                outcome,
                millis: 0,
                seed: i.seed.clone(),
                message: i.why.clone().filter(|_| outcome == TestOutcome::Failed).unwrap_or_default(),
            });
        }
    }
    out
}
type Output = (Format, bool, Vec<(String, Kept)>);
/// Each output with the files that go with it: the settings of a model checker, or the recordings
/// that a list names. Any other output stands alone.
fn together(kept: &[Artifact]) -> Vec<Output> {
    let mut out = Vec::new();
    for a in kept {
        let Some(format) = a.format.as_deref().and_then(::evidence::format::named) else { continue };
        let goes_along = |a: &Artifact| match format {
            Format::Tlc => a.name.ends_with(".cfg"),
            Format::Evidence => !a.name.ends_with(".json"),
            _ => false,
        };
        // More than is read is still kept as a file of the run.
        if goes_along(a) || a.size > ::evidence::format::LARGEST {
            continue;
        }
        let others = kept.iter().filter(|b| b.format == a.format && b.about == a.about && goes_along(b));
        // With several models in one step, each has its settings beside it under the same name.
        let stem = |a: &Artifact| a.name.rsplit_once('.').map_or(a.name.clone(), |(s, _)| s.to_owned());
        let own: Vec<_> = others.clone().filter(|b| format != Format::Tlc || stem(b) == stem(a)).collect();
        let along = if own.is_empty() { others.collect() } else { own };
        let file = |a: &Artifact| {
            let name = a.name.rsplit('/').next().unwrap_or(&a.name).to_owned();
            (name, Kept { hash: a.hash.clone(), size: a.size, media: a.media.clone() })
        };
        let files = std::iter::once(a).chain(along).map(file).collect();
        out.push((format, a.about.as_deref() == Some("model"), files));
    }
    out
}

fn react(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind == "step.changed" {
        return tx.as_system("what a step made is recorded by Plumbline and not by a member", |tx| step_ended(tx, e));
    }
    if e.kind == "run.finished" {
        let run = e.data["run"].as_str().unwrap_or_default();
        return tx.as_system("what a run found is recorded by Plumbline and not by a member", |tx| {
            ::evidence::without::over(tx, run)
        });
    }
    try_soon(tx, e)?;
    if e.kind == "ticket.reopened" {
        let ticket = e.data["ticket"].as_str().unwrap_or_default().to_owned();
        return tx.as_system("what still counts for it is not the choice of whoever reopened it", |tx| {
            standing::reopened(tx, ticket)
        });
    }
    if e.kind == "pull.merged" {
        let on = format!("pull:{}", e.data["pull"].as_u64().unwrap_or_default());
        return tx.as_system("what a merge relied on is kept, whoever merged", |tx| {
            ::evidence::ops::merged(tx, &on).map(|_| ())
        });
    }
    if e.kind == "policy.changed" {
        return tx.as_system("what policy asks of evidence holds in places its author may not see", |tx| {
            let one = e.data["place"].as_str().and_then(|p| p.strip_prefix("repo:")).map(str::to_owned);
            let all = match one {
                Some(id) => tx.get::<Repo>(&id)?.into_iter().collect(),
                None => tx.list::<Repo>(&(), None, usize::MAX)?.items,
            };
            for r in all.into_iter().filter(Repo::is_here) {
                standing::changed(tx, &r.id, None)?;
            }
            Ok(())
        });
    }
    if e.kind != "branch.moved" {
        return Ok(());
    }
    tx.as_system("what a push means for evidence is not the pusher's choice", |tx| {
        let id = e.data["repo"].as_str().unwrap_or_default().to_owned();
        let Some(repo) = tx.get::<Repo>(&id)? else { return Ok(()) };
        if e.data["branch"] != repo.default_branch.as_str() {
            return Ok(());
        }
        let commit = |f: &str| e.data[f].as_str().and_then(|s| s.parse::<Oid>().ok());
        if let Some(to) = commit("to") {
            uses::main_moved(tx, &id, commit("from"), to)?;
        }
        ::evidence::usual::main_moved(tx, &id)?;
        standing::main_moved(tx, &id)
    })
}

/// Rings when nothing happened to an agent's change for a while, to try its tests without it.
pub const TRY: &str = "evidence.try_by_itself";
/// Long enough for an agent to link the rest of its checks, or to push once more.
const QUIET: u64 = 120_000;
fn try_soon(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let text = |k: &str| e.data[k].as_str().unwrap_or_default().to_owned();
    let who = tx.actor().member.clone();
    let into = |v: &Tx| Ok::<_, Fault>(v.by::<Pull>("into", &(text("repo"),), None, usize::MAX)?.items);
    tx.as_system("whether tests notice a change is found out for everyone who reads it", |tx| {
        let about: Vec<Pull> = match e.kind.as_str() {
            "pull.moved" => tx.get::<Pull>(&e.data["pull"].as_u64().unwrap_or_default())?.into_iter().collect(),
            "claim.match_proposed" => into(tx)?.into_iter().filter(|p| p.author.member == who).collect(),
            "evidence.arrived" => {
                let on = |p: &Pull| {
                    let tried = p.trial.as_ref().and_then(|t| t.commit);
                    [Some(p.head), tried].into_iter().flatten().any(|c| e.data["commit"] == c.to_string().as_str())
                };
                into(tx)?.into_iter().filter(on).collect()
            }
            _ => return Ok(()),
        };
        for p in about {
            if p.state == ::pulls::model::State::Open && crate::exchanges::is_agent(tx, &p.author.member)? {
                let what = serde_json::json!({ "pull": p.id, "head": p.head });
                tx.at(TRY, &p.scope(), what, tx.now() + QUIET)?;
            }
        }
        Ok(())
    })
}
pub fn try_now(tx: &mut Tx, payload: &serde_json::Value) -> Result<(), Fault> {
    let p = tx.get::<Pull>(&payload["pull"].as_u64().unwrap_or_default())?;
    let still = |p: &Pull| p.state == ::pulls::model::State::Open && payload["head"] == p.head.to_string().as_str();
    match p.filter(still) {
        Some(p) => ::evidence::without::by_itself(tx, &p.subject()).map(|_| ()),
        None => Ok(()),
    }
}

/// What is still to be shown on a change that an agent made (FAC-12), as far as the agent can see
/// the tickets that ask for it.
pub(crate) fn owed(v: &View, on: &str, who: &Actor) -> Result<Vec<Unproven>, Fault> {
    let owed = ::evidence::owed::of(v, on)?;
    let mut out = Vec::new();
    for (ticket, claim) in owed.claims {
        let Some(t) = v.get::<Ticket>(&ticket)? else { continue };
        if v.level_for(who, &t.scope())? >= Level::Read {
            out.push(Unproven { on: on.to_owned(), claim: Some(claim) });
        }
    }
    if owed.before_and_after {
        out.push(Unproven { on: on.to_owned(), claim: None });
    }
    Ok(out)
}
