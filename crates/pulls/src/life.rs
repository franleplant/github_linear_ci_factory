//! How pull requests move (LIFE-1), and what makes them move by themselves.

use crate::change;
use crate::model::*;
use crate::others::{About, others};
use crate::ready::{self, Asking, Standing};
use code::Repo;
use code::gate::{self, Move, Through};
use code::model::HEADS;
use kernel::op::RefusalCode;
use kernel::*;
use objects::{Oid, walk};
use rules::pulls::{self as rule, Cause, Moving, Refused};
use serde_json::json;
use std::collections::BTreeSet;

/// What the actor may do with a pull request, for the table in LIFE-1.
fn moving(tx: &Tx, p: &Pull, s: Option<&Standing>) -> Result<Moving, Fault> {
    let level = tx.level(&p.scope())?;
    Ok(Moving {
        author: p.is_author(&tx.actor().member) && level >= Level::Read,
        write: level >= Level::Write,
        system: false,
        nothing_missing: s.is_some_and(|s| s.items.is_empty()),
        needs_queue: s.is_some_and(|s| s.needs_queue),
        branch_exists: true,
    })
}
pub(crate) fn refuse(why: Refused, p: &Pull, cause: Cause) -> Fault {
    let word = match p.state {
        State::Draft => "a draft",
        State::Open => "open",
        State::Queued => "in the merge queue",
        State::Merged => "merged",
        State::Closed => "closed",
    };
    match why {
        Refused::NotFromHere if p.state == State::Merged => {
            Fault::conflict("This pull request is merged, which is final. To take it back, revert it.")
        }
        Refused::NotFromHere if p.state == State::Queued && matches!(cause, Cause::MergedDirectly) => {
            Fault::conflict("This is in the merge queue already, and merges from there.")
        }
        Refused::NotFromHere => Fault::conflict(format!("This pull request is {word}, so this cannot be done now.")),
        Refused::NotAllowed => Fault::refuse(
            kernel::op::RefusalCode::Forbidden,
            "Only its author or someone with write access to the repository can do this.",
        ),
        Refused::NotReady => Fault::conflict("Something is still needed before this can merge."),
        Refused::NeedsQueue => {
            Fault::conflict(format!("{} changes only through the merge queue. Add this to the queue.", p.into))
        }
        Refused::NoBranch => {
            Fault::conflict(format!("The branch {} no longer exists. Push it again, then reopen this.", p.from.branch))
        }
    }
    .with(json!({ "state": p.state }))
}

/// Saves a pull request that is allowed to change.
pub(crate) fn save(tx: &mut Tx, p: &mut Pull) -> Result<(), Fault> {
    p.updated_at = tx.now();
    tx.as_system("an author without write access can change their own", |tx| tx.put(p))
}

fn enter(tx: &mut Tx, p: &mut Pull, to: State, reason: Option<String>) -> Result<(), Fault> {
    let from = std::mem::replace(&mut p.state, to);
    if to.is_finished() || to == State::Draft {
        p.auto = None;
    }
    if to.is_finished() || to == State::Queued {
        p.waits_for = None;
    }
    p.closed_at = to.is_finished().then(|| tx.now());
    save(tx, p)?;
    let e = Moved { pull: p.id, repo: p.repo.clone(), from, to, reason };
    change::tell(tx, p, &e)
}
/// Moves it because the actor asks for that. Merging has a function of its own.
pub(crate) fn act(tx: &mut Tx, p: &mut Pull, cause: Cause, s: Option<&Standing>) -> Result<(), Fault> {
    let mut m = moving(tx, p, s)?;
    m.branch_exists = head_of(tx, p)?.is_some();
    let to = rule::moved(p.state.rule(), cause, m).map_err(|e| refuse(e, p, cause))?;
    enter(tx, p, to.into(), None)
}
/// Another organization has the repository now, so nothing more can merge into what is left here.
/// Whoever gave it away could have closed each of them.
fn repository_left(tx: &mut Tx, repo: &str) -> Result<(), Fault> {
    let m = Moving { write: true, system: true, ..Moving::default() };
    for mut p in tx.by::<Pull>("repo", &(repo, false), None, usize::MAX)?.items {
        let to = rule::moved(p.state.rule(), Cause::Closed, m).map_err(|e| refuse(e, &p, Cause::Closed))?;
        enter(tx, &mut p, to.into(), Some("The repository is in another organization now.".into()))?;
    }
    Ok(())
}
/// Moves it as a consequence of something else, such as an entry leaving the queue.
pub(crate) fn by_itself(tx: &mut Tx, p: &mut Pull, cause: Cause, reason: Option<String>) -> Result<(), Fault> {
    let m = Moving {
        author: false,
        write: false,
        system: true,
        nothing_missing: matches!(cause, Cause::Queued),
        needs_queue: true,
        branch_exists: true,
    };
    let to = rule::moved(p.state.rule(), cause, m).map_err(|e| refuse(e, p, cause))?;
    enter(tx, p, to.into(), reason)
}

/// Where its branch is now. Nothing if the branch is gone.
pub(crate) fn head_of(v: &View, p: &Pull) -> Result<Option<Oid>, Fault> {
    v.as_system("the author pushed it, whoever looks now", |v| {
        Ok(match v.get::<Repo>(&p.from.repo)? {
            Some(r) => change::tip(v, &r, &p.from.branch)?,
            None => None,
        })
    })
}

/// Whether commits can be relied on where they are going (ACC-14), and who made them.
fn provenance(tx: &mut Tx, p: &Pull, from: &Repo, own: &[Oid]) -> Result<(Origin, BTreeSet<Contributor>), Fault> {
    let at = gate::current(tx, from, &format!("{HEADS}{}", p.from.branch))?;
    let at = at.ok_or_else(|| Fault::Broken("a pull request from a branch that is not there".into()))?;
    let content = at.target().to_string();
    let scope = p.scope();
    let mut origin = tx.origin(&scope, &[&content], None)?;
    if from.id == p.repo {
        origin = at.origin().clone();
    } else if origin.untrusted.is_none() {
        // Whoever opens it may be trusted here without having made the commits.
        let pusher = Actor::member(at.moved_by(), "git");
        let known = tx.level_for(&pusher, &scope)? >= Level::Write;
        origin.untrusted = at.origin().untrusted.or((!known).then_some(kernel::trust::Untrusted::Author));
    }
    let mut who = BTreeSet::new();
    for c in own {
        let by = tx.get::<Pushed>(&(from.id.clone(), c.to_string()))?.map(|p| p.by);
        // Nobody wrote those that Plumbline made to join two branches.
        if by.as_ref().is_some_and(|b| b.member.is_empty()) {
            continue;
        }
        who.insert(by.unwrap_or_else(|| Contributor { member: at.moved_by().into(), run: None, asked_by: None }));
    }
    Ok((origin, who))
}

/// How many commits of one change are looked at one by one. Beyond that, whoever pushed last
/// answers for the rest.
const MANY: usize = 2000;

/// Takes up the commits its branch has now, as a new version. Called as the system.
pub(crate) fn take_up(tx: &mut Tx, p: &mut Pull, head: Oid, why: Why) -> Result<(), Fault> {
    let into = change::repo(tx, &p.repo)?;
    let from = change::repo(tx, &p.from.repo)?;
    let mut s = into.reader(tx)?;
    if from.id != into.id {
        let new = change::bring(&from.reader(tx)?, &s, head)?;
        change::store(tx, &into, &new)?;
        s = into.reader(tx)?;
    }
    let onto = change::tip(tx, &into, &p.into)?;
    let own: Vec<Oid> = match onto {
        Some(o) => change::commits(&s, o, head, MANY)?.into_iter().map(|c| c.0).collect(),
        None => vec![head],
    };
    p.head = head;
    let (content, who) = provenance(tx, p, &from, &own)?;
    p.content = content;
    p.contributors.extend(who);
    p.versions += 1;
    gate::keep(tx, &into, &p.kept_as("head"), Some(head))?;
    change::refresh(tx, p)?;
    let base = match (&p.trial, onto) {
        (Some(t), _) => t.base,
        (None, Some(o)) => walk::merge_bases(&s, o, head).map_err(code::packs::fault)?.first().copied(),
        _ => None,
    };
    tx.put(&Version {
        size: crate::files::size(&s, base, head)?,
        weight: crate::unattended::weigh(&s, onto, base, head)?,
        pull: p.id,
        repo: p.repo.clone(),
        number: p.versions,
        head,
        base,
        by: tx.actor().author(),
        why,
        at: tx.now(),
    })
}

/// Merges it, or refuses with what is missing (G2). The branch and the pull request move in one
/// commit of the log, so neither is ever there without the other.
pub(crate) fn merge(tx: &mut Tx, p: &mut Pull, asking: &Asking, bypass: Option<Bypass>) -> Result<(), Fault> {
    let s = tx.as_system("what is missing does not depend on who asks", |tx| ready::standing(tx, p, asking))?;
    let automatic = asking.unattended;
    let mut m = moving(tx, p, Some(&s))?;
    if let (true, Some(a)) = (automatic, &p.auto) {
        // It is still whoever asked for this who merges, with what they may do now.
        m.write = code::fix::may_write(tx, &a.by, &p.repo)?;
    }
    let Standing { items, landing, trial, repo, rules, merge, met, .. } = s;
    let cause = Cause::MergedDirectly;
    if let Err(e) = rule::moved(p.state.rule(), cause, m) {
        let refusal = refuse(e, p, cause);
        if e != Refused::NotReady {
            return Err(refusal);
        }
        let items = ready::visible(tx, items)?;
        let mut text: Vec<String> = items.iter().map(|i| i.text.clone()).collect();
        if items.iter().any(|i| i.what == ready::What::CheckFailed) {
            text.extend((others(tx)?.tests)(tx, p)?);
        }
        let e = Fault::conflict(format!("This cannot merge yet. {}", text.join(" "))).with(json!({ "needed": items }));
        return Err(rulebook::because(tx, e, &ready::rules_of(&items, &p.repo), &p.subject(), &p.scope())?);
    }
    let (Some(l), Some(t)) = (landing, trial) else {
        return Err(Fault::Broken("nothing is missing, and there is nothing to merge".into()));
    };
    if automatic && merge.untrusted.is_none() {
        accept_by_policy(tx, p, &rules)?;
    }
    change::store(tx, &repo, &l.made)?;
    let name = format!("{HEADS}{}", p.into);
    let to = Move { name, from: Some(t.onto), to: Some(l.commit) };
    tx.as_system("whether it may merge was decided just before", |tx| {
        gate::move_ref(tx, &repo, &to, &Through::Merge(merge))
    })?;
    let landed = Landed {
        commit: l.commit,
        tested: None,
        before: t.onto,
        method: l.method,
        by: p.auto.as_ref().filter(|_| automatic).map_or_else(|| tx.actor().author(), |a| a.by.author()),
        automatic,
        at: tx.now(),
        rules: rules
            .iter()
            .filter(|r| !r.rule.report_only)
            .map(|r| RuleUsed { id: r.id.clone(), version: r.version })
            .collect(),
        met,
        bypass,
    };
    land(tx, p, landed)
}

/// Accepts what came from outside for a pull request that merges by itself, because a rule of the
/// branch says so (ACC-14).
pub fn accept_by_policy(tx: &mut Tx, p: &Pull, rules: &[code::model::Rule]) -> Result<(), Fault> {
    if tx.is_trusted(&p.scope(), &p.content)? {
        return Ok(());
    }
    if let Some(under) = p.auto.as_ref().and_then(|a| a.under.as_ref()) {
        let l = tx.as_system("whose policy it is", |tx| crate::unattended::still(tx, p, under, About::Merge))?.ok();
        let set_by = l.filter(|l| l.limits.allow_untrusted).map(|l| l.set_by.member);
        return tx.accept_by_policy(&p.scope(), &p.content, set_by.is_some(), &set_by.unwrap_or_default());
    }
    let set_by =
        rules.iter().find(|r| r.rule.review.allow_untrusted && !r.rule.report_only).map(|r| r.set_by.member.clone());
    tx.accept_by_policy(&p.scope(), &p.content, set_by.is_some(), &set_by.unwrap_or_default())
}

/// Records that the target branch has it. The queue calls this too, in the commit that moves the
/// branch.
pub fn land(tx: &mut Tx, p: &mut Pull, l: Landed) -> Result<(), Fault> {
    let e = Merged {
        pull: p.id,
        repo: p.repo.clone(),
        into: p.into.clone(),
        commit: l.commit,
        automatic: l.automatic,
        bypassed: l.bypass.is_some(),
    };
    p.landed = Some(l);
    p.left_queue = None;
    enter(tx, p, State::Merged, None)?;
    change::tell(tx, p, &e)?;
    if let Some(original) = p.reverts {
        let e = Reverted { pull: original, repo: p.repo.clone(), by: p.id };
        tx.emit(&p.scope(), &subject(original), &e)?;
    }
    Ok(())
}
/// Records that the queue has it now, because the actor asks for that. The caller has made sure
/// that nothing is missing.
pub fn enter_queue(tx: &mut Tx, p: &mut Pull) -> Result<(), Fault> {
    let m = Moving { nothing_missing: true, branch_exists: true, needs_queue: true, ..moving(tx, p, None)? };
    let to = rule::moved(p.state.rule(), Cause::Queued, m).map_err(|e| refuse(e, p, Cause::Queued))?;
    p.left_queue = None;
    enter(tx, p, to.into(), None)
}
/// The queue says that its entry is gone, with the reason.
pub fn left_queue(tx: &mut Tx, id: u64, reason: &str) -> Result<(), Fault> {
    let Some(mut p) = tx.get::<Pull>(&id)?.filter(|p| p.state == State::Queued) else { return Ok(()) };
    p.left_queue = Some(LeftQueue { reason: reason.into(), head: p.head, at: tx.now() });
    by_itself(tx, &mut p, Cause::LeftQueue, Some(reason.into()))
}

/// The queue found out more about why an entry of these commits had to leave.
pub fn explain_left(tx: &mut Tx, id: u64, head: Oid, reason: &str) -> Result<(), Fault> {
    let Some(mut p) = tx.get::<Pull>(&id)? else { return Ok(()) };
    match &mut p.left_queue {
        Some(l) if l.head == head => l.reason = reason.into(),
        _ => return Ok(()),
    }
    tx.put(&p)
}

/// Something about it changed. Notes whether it waits on its author now, and merges or queues it
/// if someone asked for that and nothing is missing. Other areas call this when evidence or
/// tickets change.
pub fn touched(tx: &mut Tx, id: u64) -> Result<(), Fault> {
    let Some(mut p) = tx.get::<Pull>(&id)?.filter(|p| !p.state.is_finished()) else { return Ok(()) };
    let noted = others(tx)?.noted;
    if p.state == State::Queued {
        return noted(tx, &p);
    }
    if p.state == State::Open && p.auto.as_ref().is_none_or(|a| a.under.is_some()) {
        let covers = crate::unattended::that_covers(tx, &p)?;
        let auto = covers.map(|l| {
            let at = p.auto.as_ref().map_or(tx.now(), |a| a.at);
            let under = Some(Under { id: l.id, version: l.version });
            Auto { by: Actor::member(&l.set_by.member, "policy"), at, under }
        });
        if auto != p.auto {
            p.auto = auto;
            tx.put(&p)?;
        }
    }
    let auto = p.auto.clone();
    if auto.is_some() {
        // Checks have to run on what will land, and nobody is there to ask for that.
        change::refresh(tx, &mut p)?;
        tx.put(&p)?;
    } else if let t @ Some(_) = change::trial(tx, &p)?
        && t != p.trial
    {
        // Checks that report on this find the pull request by it.
        p.trial = t;
        tx.put(&p)?;
    }
    noted(tx, &p)?;
    let asking = Asking { unattended: auto.is_some(), ..Asking::default() };
    let s = ready::standing(tx, &p, &asking)?;
    let waits_for = s.in_short();
    if waits_for != p.waits_for {
        p.waits_for = waits_for;
        tx.put(&p)?;
    }
    if s.needs_work() != p.needs_work {
        p.needs_work = s.needs_work();
        tx.put(&p)?;
        let e = WorkNeeded { pull: p.id, repo: p.repo.clone(), needs_work: p.needs_work };
        change::tell(tx, &p, &e)?;
    }
    let Some(auto) = auto.filter(|_| s.items.is_empty()) else { return Ok(()) };
    if !code::fix::may_write(tx, &auto.by, &p.repo)? {
        return Ok(());
    }
    match others(tx)?.enqueue {
        Some(enqueue) if s.needs_queue => {
            by_itself(tx, &mut p, Cause::Queued, None)?;
            enqueue(tx, &p, &auto.by)
        }
        _ if s.needs_queue => Ok(()),
        _ => merge(tx, &mut p, &asking, None),
    }
}
/// The same, right after this commit. A busy branch has many pull requests, and whoever moves it
/// should not wait for all of them to be looked at.
fn touch_soon(tx: &mut Tx, p: &Pull) -> Result<(), Fault> {
    tx.at("pulls.look", &p.scope(), json!({ "pull": p.id }), tx.now()).map(drop)
}
pub(crate) fn look_now(tx: &mut Tx, payload: &serde_json::Value) -> Result<(), Fault> {
    if let Some(id) = payload["pull"].as_u64() {
        return touched(tx, id);
    }
    for p in tx.by::<Pull>("all", &(false,), None, usize::MAX)?.items {
        touch_soon(tx, &p)?;
    }
    Ok(())
}

/// Takes it out of the queue because it is no longer what was queued (MQ-14).
pub(crate) fn unqueue(tx: &mut Tx, p: &mut Pull, reason: &str) -> Result<(), Fault> {
    if p.state == State::Queued { by_itself(tx, p, Cause::LeftQueue, Some(reason.into())) } else { Ok(()) }
}

/// Whoever has something merge, or has it merge later, is a person, and no policy.
fn for_a_person(v: &View, who: &Actor) -> Result<bool, Fault> {
    Ok(who.run.is_none() && who.route != "policy" && v.get::<Member>(&who.member)?.is_some_and(|m| !m.is_agent()))
}
/// An agent does not merge what was given up, nor has it merge by itself. A person can, or says that they want it.
pub fn still_wanted(v: &View, p: &Pull) -> Result<(), Fault> {
    if for_a_person(v, v.actor())? {
        return Ok(());
    }
    if !(others(v)?.reworded)(v, p)?.is_empty() {
        return Err(Fault::refuse(
            RefusalCode::NeedsPerson,
            "An agent or a program changed what a person had asked for in its ticket, and no person agreed yet, so only a person can have this merge. `reworded` of `tickets.get` says what is different. Ask whoever wrote it to look.",
        ));
    }
    if !(others(v)?.given_up)(v, p)? {
        return Ok(());
    }
    Err(Fault::refuse(
        RefusalCode::NeedsPerson,
        "This may not be wanted any more, so only a person can have it merge. `pulls.get` says why in `left_over`. Ask whoever answers for you whether they want to keep it, or close it.",
    ))
}

/// A ticket that it closes may ask for something else since an agent or a policy had it merge. It waits then, until
/// someone asks for that again. A policy goes on by itself once a person agreed. `queued_by` is who put it in the queue.
pub fn hold_if_reworded(tx: &mut Tx, id: u64, queued_by: Option<&Actor>) -> Result<(), Fault> {
    const WHY: &str = "What a person had asked for in its ticket was changed, and no person agreed yet.";
    let Some(mut p) = tx.get::<Pull>(&id)?.filter(|p| !p.state.is_finished()) else { return Ok(()) };
    let Some(by) = queued_by.cloned().or_else(|| p.auto.as_ref().map(|a| a.by.clone())) else { return Ok(()) };
    if for_a_person(tx, &by)? || (others(tx)?.reworded)(tx, &p)?.is_empty() {
        return Ok(());
    }
    if by.route == "policy" { unqueue(tx, &mut p, WHY) } else { hold_back(tx, id, WHY) }
}

/// Its work was stopped. It leaves the queue and no longer merges by itself, whatever a policy says,
/// until someone asks for that again.
pub fn hold_back(tx: &mut Tx, id: u64, reason: &str) -> Result<(), Fault> {
    let Some(mut p) = tx.get::<Pull>(&id)?.filter(|p| !p.state.is_finished()) else { return Ok(()) };
    unqueue(tx, &mut p, reason)?;
    let was_on = p.auto.take().is_some();
    p.by_hand = true;
    save(tx, &mut p)?;
    if was_on {
        tx.emit(&p.scope(), &p.subject(), &crate::model::AutoMerge { pull: p.id, repo: p.repo.clone(), on: false })?;
    }
    Ok(())
}
/// Which open pull requests come from a branch, or go into it.
fn at(v: &View, index: &str, repo: &str, branch: &str) -> Result<Vec<Pull>, Fault> {
    Ok(v.by::<Pull>(index, &(repo, branch), None, usize::MAX)?.items)
}

/// What pull requests do when something happens elsewhere, in the same commit.
pub(crate) fn react(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let text = |k: &str| e.data[k].as_str().unwrap_or_default().to_owned();
    match e.kind.as_str() {
        "branch.moved" => {
            let (repo, branch) = (text("repo"), text("branch"));
            let Ok(to) = text("to").parse::<Oid>() else { return Ok(()) };
            remember(tx, &repo, &branch, text("from").parse().ok(), to)?;
            for mut p in at(tx, "from", &repo, &branch)? {
                // One that was opened in the same step as its branch has these commits already.
                if p.head == to {
                    continue;
                }
                unqueue(tx, &mut p, "It has new commits.")?;
                let why = if e.data["rewritten"] == true { Why::Rewritten } else { Why::Pushed };
                take_up(tx, &mut p, to, why)?;
                save(tx, &mut p)?;
                let by = tx.actor().member.clone();
                crate::reviewers::ask_again(tx, &mut p, &by)?;
                crate::hand::follow(tx, &p, &by)?;
                let e = Updated { pull: p.id, repo: p.repo.clone(), version: p.versions, head: to };
                change::tell(tx, &p, &e)?;
            }
            crate::stack::follow(tx, &repo, &branch, text("from").parse().ok())?;
            for p in at(tx, "into", &repo, &branch)? {
                touch_soon(tx, &p)?;
            }
        }
        "branch.deleted" => {
            for p in at(tx, "into", &text("repo"), &text("branch"))? {
                touch_soon(tx, &p)?;
            }
        }
        // A rule for every repository changes what is needed everywhere.
        "policy.changed" => {
            tx.at("pulls.look", &Scope::org(), json!({}), tx.now())?;
        }
        "branch_rule.changed" if text("repo") == code::model::EVERY => {
            tx.at("pulls.look", &Scope::org(), json!({}), tx.now())?;
        }
        "branch_rule.changed" | "unattended_policy.changed" => {
            for p in tx.by::<Pull>("repo", &(text("repo"), false), None, usize::MAX)?.items {
                touch_soon(tx, &p)?;
            }
        }
        // Whoever approved or asked for changes may count now, or not any more.
        "access.given"
        | "member.changed"
        | "member.role_changed"
        | "member.removed"
        | "agent.sponsor_changed"
        | "team.joined"
        | "team.left"
        | "team.placed"
        | "team.taken_out" => {
            tx.at("pulls.look", &Scope::org(), json!({}), tx.now())?;
        }
        "repository.moved" => repository_left(tx, &text("repo"))?,
        "check.reported" => {
            for p in tx.by::<Pull>("tree", &(text("repo"), text("tree")), None, usize::MAX)?.items {
                touched(tx, p.id)?;
            }
        }
        "pull.moved" if e.data["to"] == "closed" || e.data["to"] == "merged" => {
            if let Some(p) = tx.get::<Pull>(&e.data["pull"].as_u64().unwrap_or_default())? {
                crate::hand::follow(tx, &p, "")?;
                // What builds on it does not wait for it any more.
                for a in crate::stack::above(tx, &p)? {
                    touch_soon(tx, &a)?;
                }
            }
        }
        "pull.created"
        | "pull.updated"
        | "pull.edited"
        | "pull.unsure_said"
        | "pull.assumption_settled"
        | "pull.moved"
        | "pull.retargeted"
        | "pull.reviewed"
        | "pull.review_set_aside"
        | "pull.accepted"
        | "pull.commented"
        | "pull.comment_changed"
        | "pull.thread_settled"
        | "pull.review_asked"
        | "pull.auto_merge" => {
            if let Some(id) = e.data["pull"].as_u64() {
                if matches!(e.kind.as_str(), "pull.created" | "pull.updated" | "pull.moved" | "pull.retargeted") {
                    crate::reviewers::ask_owners(tx, id)?;
                }
                if matches!(e.kind.as_str(), "pull.created" | "pull.moved") {
                    crate::reviewers::ask_who_made(tx, id)?;
                }
                touched(tx, id)?;
            }
        }
        "pull.merged" => {
            if let Some(p) = tx.get::<Pull>(&e.data["pull"].as_u64().unwrap_or_default())? {
                crate::stack::merged(tx, &p)?;
                crate::branches::merged(tx, &p)?;
            }
            for p in tx.by::<Pull>("after", &(e.data["pull"].as_u64().unwrap_or_default(),), None, usize::MAX)?.items {
                touched(tx, p.id)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Keeps who brought commits to a branch that people work on. What reaches the default branch was
/// brought to it by a pull request or is nobody's proposal.
fn remember(tx: &mut Tx, repo: &str, branch: &str, from: Option<Oid>, to: Oid) -> Result<(), Fault> {
    let repo = change::repo(tx, repo)?;
    if branch == repo.default_branch {
        return Ok(());
    }
    let hidden: Vec<Oid> = from.into_iter().chain(change::tip(tx, &repo, &repo.default_branch)?).collect();
    let by = Contributor::from(tx.actor());
    let s = repo.reader(tx)?;
    for (commit, _) in walk::log(&s, &[to], &hidden, 0, MANY).map_err(code::packs::fault)? {
        if tx.get::<Pushed>(&(repo.id.clone(), commit.to_string()))?.is_none() {
            tx.put(&Pushed { repo: repo.id.clone(), commit, by: by.clone() })?;
        }
    }
    Ok(())
}
