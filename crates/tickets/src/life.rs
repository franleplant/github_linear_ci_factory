//! How tickets move (LIFE-3, PLAN-10, TKT-11, TKT-12, TKT-23, TKT-24).

use crate::flow::Flow;
use crate::links::{On, closers, ripple};
use crate::model::*;
use kernel::*;
use rules::lease::{self, LeaseError};
use rules::tickets::{self as rule, Changes, Next};
use serde_json::{Value, json};

/// A ticket the actor can see, as it is now. If its hold ran out, that is recorded first.
pub fn load(tx: &mut Tx, id: &str) -> Result<Ticket, Fault> {
    let id = match tx.get::<Ticket>(&id.to_owned())? {
        Some(t) => t.id,
        None => return Err(Fault::not_found("such ticket")),
    };
    expire(tx, &id)?;
    tx.get::<Ticket>(&id)?.ok_or_else(|| Fault::not_found("such ticket"))
}
/// A ticket the actor can change.
pub fn mine(tx: &mut Tx, id: &str) -> Result<Ticket, Fault> {
    let t = load(tx, id)?;
    tx.require(&t.scope(), Level::Write)?;
    Ok(t)
}

/// Records that a hold ran out, at the moment it did.
pub fn expire(tx: &mut Tx, id: &String) -> Result<(), Fault> {
    tx.as_system("a hold that ran out is over, whoever looks", |tx| {
        let Some(mut t) = tx.get::<Ticket>(id)?.filter(|t| t.has_expired(tx.now())) else { return Ok(()) };
        let Some(h) = t.hold.clone() else { return Ok(()) };
        let from = t.category;
        t.run_out();
        // Nothing is wrong with an agent that stops while its ticket has to wait, so it stays the agent's.
        let keeps = t.waiting && crate::given::of(tx, id)?.is_some_and(|g| g.elsewhere && g.agent == h.holder);
        t.assignee = keeps.then(|| h.holder.clone());
        Flow::of(tx, &t.team)?.fit(&mut t);
        tx.put(&t)?;
        record(tx, &t, Some(from), Some(Cause::HoldEnded), h.until.unwrap_or(tx.now()), &h.holder)?;
        tx.emit(&t.scope(), &t.subject(), &said::Expired { ticket: t.id.clone(), holder: h.holder })
    })
}
/// Rings when a hold may have run out. It says so, or waits for the hold's new end.
pub fn hold_may_end(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["ticket"].as_str().unwrap_or_default().to_owned();
    let Some(t) = tx.get::<Ticket>(&id)? else { return Ok(()) };
    match &t.hold {
        Some(h) if payload["epoch"] == json!(h.epoch) => match h.until {
            Some(until) if until > tx.now() => watch(tx, &t),
            // Stopped: whoever starts the clock again sets a new timer.
            None => Ok(()),
            Some(_) => expire(tx, &id),
        },
        _ => Ok(()),
    }
}
fn watch(tx: &mut Tx, t: &Ticket) -> Result<(), Fault> {
    if let Some((h, until)) = t.hold.as_ref().and_then(|h| Some((h, h.until?))) {
        tx.at("tickets.hold", &t.scope(), json!({ "ticket": t.id, "epoch": h.epoch }), until)?;
    }
    Ok(())
}

/// Who holds it, in words for whoever is refused.
pub fn holder_name(v: &View, holder: &str) -> String {
    v.get::<Member>(&holder.to_owned()).ok().flatten().map_or_else(|| "Someone".into(), |m| m.name)
}

pub fn lease_fault(v: &View, _: LeaseError, t: &Ticket) -> Fault {
    let hold = json!({ "hold": t.hold });
    match &t.hold {
        // Such as an agent that stopped and begins again, and has forgotten which claim it was.
        Some(h) if h.holder == v.actor().member => Fault::conflict(format!(
            "You hold this ticket already. Go on with it, and quote epoch {} when you change it.",
            h.epoch
        )),
        Some(h) => {
            let name = holder_name(v, &h.holder);
            Fault::conflict(format!("{name} holds this ticket now. Pick another, or wait until they release it."))
        }
        None => Fault::conflict("Your hold on this ticket has ended. Take it again with tickets.claim to go on."),
    }
    .with(hold)
}

/// A held ticket changes only through its holder, or someone who manages the team (TKT-23).
pub fn may_move(tx: &Tx, t: &Ticket, epoch: Option<u64>) -> Result<(), Fault> {
    let held = match (&t.hold, epoch) {
        (None, None) => return Ok(()),
        (_, Some(e)) => lease::check(&t.lease(), &tx.actor().member, e, tx.now()),
        (Some(h), None) if h.holder == tx.actor().member => {
            return Err(Fault::invalid("You hold this ticket. Send the epoch you were given when you claimed it.")
                .with(json!({ "hold": t.hold })));
        }
        (Some(_), None) => Err(LeaseError::Held),
    };
    match held {
        Err(e) if tx.level(&t.scope())? < Level::Manage => Err(lease_fault(tx, e, t)),
        _ => Ok(()),
    }
}

/// Refuses a push to the branch a ticket is worked on, unless the actor holds the ticket or nobody
/// does (TKT-23). Those who manage the team can always push. Reads as the system, and names only
/// what the actor can see.
pub fn may_push(v: &View, ticket: &str, branch: &str) -> Result<(), Fault> {
    let me = &v.actor().member;
    let found = v.as_system("the hold counts for everyone who can push, also if they cannot see the ticket", |v| {
        let Some(t) = v.get::<Ticket>(&ticket.to_owned())?.filter(|t| !t.category.is_closed()) else { return Ok(None) };
        not_paused(v, &t)?;
        let last = v.list::<Moved>(&(&t.id,), None, usize::MAX)?.items.pop();
        let last = last.filter(|m| m.cause == Some(Cause::HoldEnded)).map(|m| m.by);
        Ok(lease::may_push(&t.lease(), last.as_ref(), me, v.now()).err().map(|e| (t, e)))
    })?;
    let Some((t, e)) = found else { return Ok(()) };
    let level = v.level(&t.scope())?;
    if level >= Level::Manage {
        return Ok(());
    }
    let go_on = "Push to a new branch instead, so that your work is not lost.";
    if level < Level::Read {
        return Err(Fault::conflict(format!("Someone else holds the work that {branch} is for. {go_on}")));
    }
    let (id, hold) = (&t.id, t.hold.as_ref().filter(|_| e == LeaseError::Held));
    let said = match hold {
        Some(h) => {
            let name = v.get::<Member>(&h.holder)?.map_or_else(|| "Someone else".into(), |m| m.name);
            format!("{name} holds #{id} now, and {branch} is its branch. {go_on}")
        }
        None => format!(
            "Your hold on #{id} has ended, and {branch} is its branch. Take it again with tickets.claim to go on, or push to a new branch."
        ),
    };
    Err(Fault::conflict(said).with(json!({ "ticket": t.id, "hold": hold })))
}

pub(crate) fn record(
    tx: &mut Tx,
    t: &Ticket,
    from: Option<Category>,
    cause: Option<Cause>,
    at: u64,
    by: &str,
) -> Result<(), Fault> {
    let seq = tx.seq();
    let mut nth = 0;
    tx.is_free::<Moved>(&(t.id.clone(), seq, nth));
    while tx.get::<Moved>(&(t.id.clone(), seq, nth))?.is_some() {
        nth += 1;
    }
    tx.put(&Moved {
        ticket: t.id.clone(),
        team: t.team.clone(),
        seq,
        nth,
        at,
        from,
        to: t.category,
        status: t.status.clone(),
        cause,
        by: by.into(),
    })?;
    t.project.as_ref().map_or(Ok(()), |p| crate::late::watch(tx, p))
}
pub fn record_new(tx: &mut Tx, t: &Ticket) -> Result<(), Fault> {
    let by = tx.actor().member.clone();
    record(tx, t, None, None, tx.now(), &by)
}

/// Moves a ticket and saves it. The caller has set everything else about it, and then calls
/// [`ripple`] if whether it is finished changed.
pub fn enter(tx: &mut Tx, t: &mut Ticket, to: Category, cause: Cause, status: Option<String>) -> Result<(), Fault> {
    enter_with(tx, t, to, cause, status, None)
}
/// The same, by someone who gave the number of a hold. The log keeps the number and whether they manage
/// the team, so that it shows by itself whether they were allowed to (see `crates/conformance`).
fn enter_with(
    tx: &mut Tx,
    t: &mut Ticket,
    to: Category,
    cause: Cause,
    status: Option<String>,
    epoch: Option<u64>,
) -> Result<(), Fault> {
    if !rule::may_move(t.category.rule(), to.rule(), cause.rule()) {
        let word = |c: Category| serde_json::to_value(c).ok().and_then(|v| Some(v.as_str()?.replace('_', " ")));
        let (from, into) = (word(t.category).unwrap_or_default(), word(to).unwrap_or_default());
        return Err(Fault::conflict(format!("A ticket that is {from} cannot become {into} this way."))
            .with(json!({ "category": t.category })));
    }
    let flow = Flow::of(tx, &t.team)?;
    let someone = matches!(cause, Cause::Planned | Cause::Claimed | Cause::TakenOver | Cause::ByHand);
    if t.category == Category::Triage && !to.is_closed() && someone {
        flow.refuse_without(t, &flow.lacks(t))?;
    }
    let (from, was) = (t.category, t.status.clone());
    if to == Category::Done && from != to {
        crate::suits::finished(tx, t)?;
    }
    if to != Category::Done {
        t.word = None;
        crate::shaken::settled(tx, t)?;
    } else if from != to && (matches!(cause, Cause::Finished | Cause::ByHand) || crate::given::is_handed_in(tx, t)?) {
        t.word = crate::word::given(tx, t)?;
    }
    if !from.is_held() && to.is_held() {
        t.home = if from == Category::NotStarted { t.status.clone() } else { flow.first(Category::NotStarted) };
    }
    t.had = None;
    t.category = to;
    t.status = status.unwrap_or_else(|| flow.first(to));
    if !to.is_held() {
        t.hold = None;
        t.home = String::new();
        if to == Category::NotStarted && from.is_held() {
            t.assignee = None;
        }
    }
    t.closed_at = to.is_closed().then(|| tx.now());
    t.updated_at = tx.now();
    let seq = tx.seq();
    t.changed.insert("status".into(), seq);
    tx.put(t)?;
    if from == to && was == t.status {
        return Ok(());
    }
    let by = tx.actor().member.clone();
    let by = if by.is_empty() { t.hold.as_ref().map(|h| h.holder.clone()).unwrap_or_default() } else { by };
    record(tx, t, Some(from), Some(cause), tx.now(), &by)?;
    // Only said where it decides, because claims are many and have to be quick.
    let decides = !matches!(cause, Cause::Planned | Cause::Claimed | Cause::HoldEnded | Cause::ReviewStarted);
    let manages = if decides { Some(tx.level(&t.scope())? >= Level::Manage) } else { None };
    let e = said::Moved { ticket: t.id.clone(), from, to, status: t.status.clone(), cause, epoch, manages };
    tx.emit(&t.scope(), &t.subject(), &e)?;
    if from.is_closed() || to.is_closed() {
        crate::targets::moved(tx, t)?;
    } else if cause != Cause::HoldEnded {
        let actor = tx.actor().clone();
        crate::targets::answered(tx, t, &actor)?;
    }
    if from != to {
        crate::intake::moved(tx, t, from)?;
        crate::overlap::asks(tx, t)?;
        if t.wanted > 0 && (from.is_closed() || to.is_closed()) {
            crate::customers::moved(tx, &t.subject(), to.is_closed())?;
        }
    }
    if to.is_closed() {
        tx.emit(&t.scope(), &t.subject(), &said::Closed { ticket: t.id.clone(), category: to })?;
        if from != to {
            crate::word::tell(tx, t)?;
        }
        crate::compact::closed(tx, t)?;
    }
    Ok(())
}

/// How long a hold lasts. People's do not run out unless they or their team want that (TKT-12).
pub fn duration(tx: &Tx, t: &Ticket, member: &str, minutes: Option<u64>) -> Result<Option<u64>, Fault> {
    const MINUTE: u64 = 60_000;
    if let Some(m) = minutes {
        crate::flow::check_minutes(m)?;
        return Ok(Some(m * MINUTE));
    }
    let flow = Flow::of(tx, &t.team)?;
    let holder: Option<Member> =
        View::as_system(tx, "how long a hold lasts depends on who has it", |v| v.get(&member.to_owned()))?;
    Ok(match holder {
        Some(m) if m.kind == MemberKind::Person => flow.person_minutes.map(|m| m * MINUTE),
        _ => Some(flow.agent_minutes * MINUTE),
    })
}

/// Gives `member` the hold and starts the clock. Saving is left to the caller.
pub(crate) fn give(tx: &mut Tx, t: &mut Ticket, member: String, length: Option<u64>, over: bool) -> Result<(), Fault> {
    let long = length.unwrap_or(u64::MAX);
    let l = if over {
        lease::take_over(t.claims, member.clone(), tx.now(), long)
    } else {
        lease::claim(&t.lease(), t.claims, member.clone(), tx.now(), long).map_err(|e| lease_fault(tx, e, t))?
    };
    t.claims = l.epoch;
    t.had = None;
    let run = tx.actor().run.clone().filter(|_| tx.actor().member == member);
    t.hold = Some(Hold { run, ..Hold::new(l, length) });
    t.assignee = Some(member);
    watch(tx, t)
}

pub fn take(tx: &mut Tx, mut t: Ticket, minutes: Option<u64>) -> Result<Ticket, Fault> {
    let me = tx.actor().member.clone();
    let length = duration(tx, &t, &me, minutes)?;
    give(tx, &mut t, me.clone(), length, false)?;
    enter(tx, &mut t, Category::InProgress, Cause::Claimed, None)?;
    tx.emit(&t.scope(), &t.subject(), &said::Claimed { ticket: t.id.clone(), holder: me, epoch: t.claims })?;
    Ok(t)
}

/// An agent that was given a ticket begins on it in this run, so it holds it from now on and nobody else takes it.
/// The same if it goes on after it said that it was done. Call as the system.
pub fn begins(tx: &mut Tx, ticket: &str, agent: &str, run: &str) -> Result<(), Fault> {
    let mut t = load(tx, ticket)?;
    match (t.category, &t.hold) {
        (Category::NotStarted, None) if t.assignee.as_deref() == Some(agent) && !t.waiting => {
            let length = duration(tx, &t, agent, None)?;
            give(tx, &mut t, agent.into(), length, false)?;
            t.hold = t.hold.map(|h| Hold { run: Some(run.into()), ..h });
            enter(tx, &mut t, Category::InProgress, Cause::Claimed, None)?;
            let e = said::Claimed { ticket: t.id.clone(), holder: agent.into(), epoch: t.claims };
            tx.emit(&t.scope(), &t.subject(), &e)
        }
        (Category::InReview, Some(h)) if h.holder == agent && closers(tx, &t.id)?.is_empty() => {
            let now = tx.now();
            set_clock(tx, &mut t, true, now)?;
            t.hold = t.hold.map(|h| Hold { run: Some(run.into()), ..h });
            enter(tx, &mut t, Category::InProgress, Cause::ReviewEnded, None)
        }
        _ => Ok(()),
    }
}
/// The agent whose change is in review goes on with it in another run, whose steps keep the ticket with it. If its
/// time ran out meanwhile and nobody took the ticket, it has it again. Call as the system.
pub fn goes_on(tx: &mut Tx, ticket: &str, agent: &str, run: &str) -> Result<(), Fault> {
    expire(tx, &ticket.to_owned())?;
    let mut t = load(tx, ticket)?;
    // A pull request may name any ticket. Only one that the agent may work on counts.
    if t.category.is_closed() || tx.level_for(&Actor::member(agent, "system"), &t.scope())? < Level::Write {
        return Ok(());
    }
    match &t.hold {
        Some(h) if h.holder == agent => {
            t.hold = t.hold.map(|h| Hold { run: Some(run.into()), ..h });
            tx.put(&t)?;
        }
        None if !t.waiting && t.assignee.as_ref().is_none_or(|a| a == agent) => {
            let length = duration(tx, &t, agent, None)?;
            give(tx, &mut t, agent.into(), length, false)?;
            t.hold = t.hold.map(|h| Hold { run: Some(run.into()), ..h });
            enter(tx, &mut t, Category::InProgress, Cause::Claimed, None)?;
            let e = said::Claimed { ticket: t.id.clone(), holder: agent.into(), epoch: t.claims };
            tx.emit(&t.scope(), &t.subject(), &e)?;
        }
        // Someone else has it by now.
        _ => return Ok(()),
    }
    if let Some(g) = crate::given::of(tx, ticket)?.filter(|g| g.agent == agent) {
        let again = crate::given::Given { ended: None, tells: None, not_started: None, silent: None, done: false, ..g };
        tx.put(&crate::given::Given { run: Some(run.into()), ..again })?;
    }
    Ok(())
}
/// The agent that holds a ticket says that it is done, and no change shows it. It is in review until a person has
/// looked, and stays with the agent so that nobody does it again. Call as the system.
pub(crate) fn hand_in(tx: &mut Tx, mut t: Ticket) -> Result<(), Fault> {
    t.hold = t.hold.map(|h| Hold { paused: None, ..h });
    let now = tx.now();
    set_clock(tx, &mut t, false, now)?;
    review(tx, &mut t)
}

/// For someone with manage access: ends the hold there is and starts another (LIFE-3).
pub fn take_over(tx: &mut Tx, mut t: Ticket, to: String, minutes: Option<u64>) -> Result<Ticket, Fault> {
    let length = duration(tx, &t, &to, minutes)?;
    let from = t.hold.as_ref().map(|h| h.holder.clone()).unwrap_or_default();
    give(tx, &mut t, to.clone(), length, true)?;
    enter(tx, &mut t, Category::InProgress, Cause::TakenOver, None)?;
    let e = said::TakenOver { ticket: t.id.clone(), from, holder: to, epoch: t.claims };
    tx.emit(&t.scope(), &t.subject(), &e)?;
    Ok(t)
}

/// Gives a ticket to whoever goes on with the work on it, whether someone holds it or not. The caller checked
/// that whoever holds it now gave the work away, or that it can be started.
pub fn hand_on(tx: &mut Tx, mut t: Ticket, to: String) -> Result<Ticket, Fault> {
    if t.hold.is_some() {
        return take_over(tx, t, to, None);
    }
    let length = duration(tx, &t, &to, None)?;
    give(tx, &mut t, to.clone(), length, false)?;
    enter(tx, &mut t, Category::InProgress, Cause::Claimed, None)?;
    tx.emit(&t.scope(), &t.subject(), &said::Claimed { ticket: t.id.clone(), holder: to, epoch: t.claims })?;
    Ok(t)
}

/// Ends what someone who is no longer here has to do with an open ticket, and leaves it to someone
/// else or to nobody. Whoever gets it still has to claim it. Call as the system.
pub fn pass_on(tx: &mut Tx, mut t: Ticket, to: Option<String>) -> Result<(), Fault> {
    give_back(tx, &mut t)?;
    if t.assignee == to {
        return Ok(());
    }
    t.assignee.clone_from(&to);
    tx.put(&t)?;
    tx.emit(&t.scope(), &t.subject(), &said::Assigned { ticket: t.id.clone(), member: to })
}
/// Ends the hold on a ticket, if there is one, so that anyone can take it.
pub fn give_back(tx: &mut Tx, t: &mut Ticket) -> Result<(), Fault> {
    let Some(h) = t.hold.clone() else { return Ok(()) };
    let home = Some(t.home.clone()).filter(|h| !h.is_empty());
    enter(tx, t, Category::NotStarted, Cause::HoldEnded, home)?;
    tx.emit(&t.scope(), &t.subject(), &said::Released { ticket: t.id.clone(), holder: h.holder })
}
/// Everything open that a member holds or is assigned to.
pub fn open_for(v: &View, member: &str) -> Result<Vec<Ticket>, Fault> {
    let all = v.by::<Ticket>("assignee", &(member, false), None, usize::MAX)?.items;
    Ok(all.into_iter().map(|t| t.at(v.now())).filter(|t| t.assignee.as_deref() == Some(member)).collect())
}

/// Sets any status by hand. The caller checked that they manage the team.
pub fn by_hand(tx: &mut Tx, mut t: Ticket, status: &str, reason: Option<String>) -> Result<Ticket, Fault> {
    let to = Flow::of(tx, &t.team)?.status(status)?.category;
    let was_closed = t.category.is_closed();
    let given = to.is_held() && t.hold.is_none();
    if given {
        let who = t.assignee.clone().unwrap_or_else(|| tx.actor().member.clone());
        let length = duration(tx, &t, &who, None)?;
        give(tx, &mut t, who, length, true)?;
    }
    if t.category == Category::Duplicate && to != Category::Duplicate {
        t.duplicate_of = None;
    }
    if was_closed && !to.is_closed() {
        // It is open again, whatever it is called: what merged before no longer completes it.
        t.reopened = tx.seq();
    }
    t.reason = reason;
    t.completed_anyway = to == Category::Done && missing(tx, &t)?.is_some();
    enter(tx, &mut t, to, Cause::ByHand, Some(status.into()))?;
    if let Some(h) = t.hold.clone().filter(|_| given) {
        tx.emit(&t.scope(), &t.subject(), &said::Claimed { ticket: t.id.clone(), holder: h.holder, epoch: h.epoch })?;
    }
    if was_closed {
        // As for a reopened ticket: what it waits on may have changed, and it is nobody's duplicate now.
        crate::links::refresh(tx, &[&t.id])?;
    }
    if to.is_closed() || was_closed {
        ripple(tx, On::Ticket(t.id.clone()))?;
    }
    tx.get::<Ticket>(&t.id)?.ok_or_else(|| Fault::not_found("such ticket"))
}

/// What keeps a ticket from being done, in words, or `None` (PLAN-10).
pub fn missing(tx: &Tx, t: &Ticket) -> Result<Option<String>, Fault> {
    let mut all = Vec::new();
    let pulls = View::as_system(tx, "whether a change is still open matters, seen or not", |v| closers(v, &t.id))?;
    let open = pulls.iter().filter(|p| !matches!(p.state, PullState::Merged | PullState::Closed)).count();
    if open > 0 {
        all.push(format!("{open} pull request{} that close it to merge", if open == 1 { "" } else { "s" }));
    }
    if !t.criteria_met() {
        all.push("evidence for its acceptance criteria".into());
    }
    if t.waiting {
        all.push("other work it waits on".into());
    }
    Ok((!all.is_empty()).then(|| all.join(", and ")))
}

/// Closes a ticket for good or until it is reopened, and lets everything that waited go on.
/// `epoch` is what whoever does it gave as the number of their hold.
pub fn close(
    tx: &mut Tx,
    mut t: Ticket,
    to: Category,
    cause: Cause,
    reason: Option<String>,
    epoch: Option<u64>,
) -> Result<Ticket, Fault> {
    t.reason = reason;
    enter_with(tx, &mut t, to, cause, None, epoch)?;
    ripple(tx, On::Ticket(t.id.clone()))?;
    Ok(t)
}

/// `why` is kept on the ticket for whoever goes on with it, and for those who wait on it.
pub fn reopen(tx: &mut Tx, mut t: Ticket, why: Option<String>) -> Result<Ticket, Fault> {
    let done = t.closed_at.filter(|_| t.category == Category::Done);
    t.duplicate_of = None;
    if let Some(why) = &why {
        let all: Vec<&str> = t.content().into_iter().chain([why.as_str()]).collect();
        t.origin = tx.origin(&t.scope(), &all, Some(&t.origin))?;
    }
    t.reason = None;
    t.reopened_why = why;
    t.completed_anyway = false;
    t.summary = None;
    t.reopened = tx.seq();
    // Whoever held it may be long gone, so anyone can take it, as after a release.
    t.assignee = None;
    enter(tx, &mut t, Category::NotStarted, Cause::Reopened, None)?;
    tx.emit(&t.scope(), &t.subject(), &said::Reopened { ticket: t.id.clone() })?;
    // Its own waits may have changed while nobody was looking, and others wait on it again.
    crate::links::refresh(tx, &[&t.id])?;
    ripple(tx, On::Ticket(t.id.clone()))?;
    if let Some(done) = done {
        crate::shaken::reopened(tx, &t.id, done)?;
    }
    tx.get::<Ticket>(&t.id)?.ok_or_else(|| Fault::not_found("such ticket"))
}

/// The pull requests that close a ticket, as the rule needs them. One that merged before the ticket
/// was reopened has not done what was still wanted.
fn changes(t: &Ticket, pulls: &[Pull]) -> Changes {
    Changes {
        merged: pulls.iter().any(|p| p.merged.is_some_and(|m| m > t.reopened)),
        in_review: pulls.iter().any(Pull::in_review),
        draft: pulls.iter().any(|p| p.state == PullState::Draft),
        needs_work: pulls.iter().any(|p| p.in_review() && p.needs_work),
    }
}

/// Moves a ticket to where the pull requests, evidence, and waits around it say (PLAN-10). True if
/// it was completed. The caller tells those that waited on it.
pub fn settle(tx: &mut Tx, id: &String, handed_back: bool) -> Result<bool, Fault> {
    expire(tx, id)?;
    let Some(mut t) = tx.get::<Ticket>(id)? else { return Ok(false) };
    let flow = Flow::of(tx, &t.team)?;
    let pulls = closers(tx, id)?;
    let mut c = changes(&t, &pulls);
    // What an agent says is done is in review without a change, until a person has looked.
    c.in_review |= t.category == Category::InReview && pulls.is_empty() && crate::given::is_handed_in(tx, &t)?;
    let now = tx.now();
    match rule::after_event(t.category.rule(), c, t.criteria_met(), !t.waiting, handed_back && flow.review_on_open) {
        Next::Complete if flow.complete_on_merge => {
            enter(tx, &mut t, Category::Done, Cause::Completed, None)?;
            return Ok(true);
        }
        Next::Stay | Next::Complete => {}
        Next::Review { clock_runs } => {
            set_clock(tx, &mut t, clock_runs, now)?;
            review(tx, &mut t)?;
        }
        Next::Work => {
            set_clock(tx, &mut t, true, now)?;
            enter(tx, &mut t, Category::InProgress, Cause::ReviewEnded, None)?;
        }
    }
    Ok(false)
}
fn review(tx: &mut Tx, t: &mut Ticket) -> Result<(), Fault> {
    // A team can have several statuses for review, and only entering the category picks one.
    let status = (t.category == Category::InReview).then(|| t.status.clone());
    enter(tx, t, Category::InReview, Cause::ReviewStarted, status)
}
fn set_clock(tx: &mut Tx, t: &mut Ticket, runs: bool, now: u64) -> Result<(), Fault> {
    let Some(h) = t.hold.clone() else { return Ok(()) };
    let l = if runs {
        lease::restart(h.lease(), now, h.duration())
    } else {
        lease::stop(h.lease(), now).map_err(|e| lease_fault(tx, e, t))?
    };
    let started = h.until.is_none() && l.until != u64::MAX;
    t.hold = Some(h.moved(l, h.length));
    if started { watch(tx, t) } else { Ok(()) }
}

/// The holder says that a pull request already open is ready to be looked at again.
pub fn hand_back(tx: &mut Tx, mut t: Ticket) -> Result<Ticket, Fault> {
    let c = changes(&t, &tx.as_system("whether something is open matters, seen or not", |tx| closers(tx, &t.id))?);
    if !c.in_review {
        return Err(Fault::conflict(
            "No pull request that closes this ticket is open for review. Open one, or finish the ticket without it.",
        ));
    }
    let now = tx.now();
    set_clock(tx, &mut t, c.needs_work, now)?;
    review(tx, &mut t)?;
    Ok(t)
}

/// A pull request that closes the ticket was opened for review by `member`, who can write here.
pub fn opened_for_review(tx: &mut Tx, id: &String, member: &str) -> Result<(), Fault> {
    expire(tx, id)?;
    let Some(mut t) = tx.get::<Ticket>(id)? else { return Ok(()) };
    if t.category.is_closed() || !Flow::of(tx, &t.team)?.review_on_open {
        return Ok(());
    }
    match &t.hold {
        // Someone else is on it. The link is there for them to see.
        Some(h) if h.holder != member => return Ok(()),
        Some(_) => {}
        None => {
            let length = duration(tx, &t, member, None)?;
            give(tx, &mut t, member.into(), length, false)?;
            let e = said::Claimed { ticket: t.id.clone(), holder: member.into(), epoch: t.claims };
            tx.emit(&t.scope(), &t.subject(), &e)?;
        }
    }
    let now = tx.now();
    let runs = closers(tx, id)?.iter().any(|p| p.in_review() && p.needs_work);
    set_clock(tx, &mut t, runs, now)?;
    review(tx, &mut t)
}

/// Says why an agent cannot go on with a ticket now, because all agent work for it is paused
/// (FAC-34). `crates/app` fills it in.
pub struct Pauses(pub fn(&View, &Ticket) -> Result<Option<String>, Fault>);

/// Why the actor cannot go on with a ticket because of a pause. People always can.
pub fn paused(v: &View, t: &Ticket) -> Result<Option<String>, Fault> {
    let Ok(pauses) = v.service::<Pauses>().map(|p| p.0) else { return Ok(None) };
    let me = v.as_system("only what kind of member they are", |v| v.get::<Member>(&v.actor().member.clone()))?;
    if me.is_some_and(|m| m.is_agent()) { pauses(v, t) } else { Ok(None) }
}
/// Refuses what an agent may not do while work is paused.
pub fn not_paused(v: &View, t: &Ticket) -> Result<(), Fault> {
    paused(v, t)?.map_or(Ok(()), |why| Err(Fault::conflict(why)))
}
/// Stops the clock of an agent's hold, so that it does not lose the ticket meanwhile. Answers whether
/// it did. Call as the system.
pub fn pause_hold(tx: &mut Tx, id: &str, by: &str) -> Result<bool, Fault> {
    let mut t = load(tx, id)?;
    let now = tx.now();
    let Some(h) = t.hold.as_mut() else { return Ok(false) };
    let left = match &h.paused {
        None => h.until.take().map(|u| u.saturating_sub(now)),
        // A pause of all work here counts for more than that its run waits.
        Some(p) if p.waits() && !PausedHold::is_wait(by) => p.left,
        Some(_) => return Ok(false),
    };
    h.paused = Some(PausedHold { by: by.into(), left });
    tx.put(&t)?;
    Ok(true)
}
/// Keeps the tickets that a run works on with whoever holds them while the run waits, and lets the clock run on
/// when it goes on or ends. Otherwise an agent that waits an hour for a person comes back to a ticket that is
/// someone else's (TKT-12). Call as the system.
pub fn run_waits(tx: &mut Tx, run: &str, agent: &str, about: &str, waits: bool) -> Result<(), Fault> {
    let by = format!("run:{run}");
    for (t, h) in held_in(tx, run, agent, about)? {
        if waits && !t.has_expired(tx.now()) {
            pause_hold(tx, &t.id, &by)?;
        } else if !waits && h.paused.as_ref().is_some_and(|p| p.by == by) {
            resume_hold(tx, &t.id, None)?;
        }
    }
    Ok(())
}
/// What this agent holds for this run.
pub(crate) fn held_in(v: &View, run: &str, agent: &str, about: &str) -> Result<Vec<(Ticket, Hold)>, Fault> {
    let all = v.by::<Ticket>("holder", &(agent,), None, usize::MAX)?.items.into_iter();
    let is_its = |t: &Ticket, h: &Hold| h.run.as_ref().map_or(about == t.subject(), |r| r == run);
    Ok(all.filter_map(|t| t.hold.clone().filter(|h| is_its(&t, h)).map(|h| (t, h))).collect())
}
/// An agent went a step further in its run, which keeps its tickets with it although it did nothing to them
/// (TKT-12). Otherwise one that reads and tries for half an hour loses the ticket under its hands. Call as the
/// system.
pub fn run_works(tx: &mut Tx, run: &str, agent: &str, about: &str) -> Result<(), Fault> {
    let now = tx.now();
    for (mut t, h) in held_in(tx, run, agent, about)? {
        // Not at each step, because half of its time is long enough to do the next one.
        let soon = h.until.is_some_and(|u| u > now && u - now < h.duration() / 2);
        if h.paused.is_none()
            && soon
            && let Ok(l) = lease::renew(&Some(h.lease()), &h.holder, h.epoch, now, h.duration())
        {
            t.hold = Some(h.moved(l, h.length));
            tx.put(&t)?;
        }
    }
    Ok(())
}
/// A run is over, so what its agent took by itself and did not finish is free for others (TKT-12). What it was
/// given is looked after in [`crate::given::ended`], and what is in review stays with it (TKT-24). Call as the
/// system.
pub fn run_ended(tx: &mut Tx, run: &str, agent: &str) -> Result<(), Fault> {
    for (t, _) in held_in(tx, run, agent, "")? {
        let was_given = crate::given::of(tx, &t.id)?.is_some_and(|g| g.run.as_deref() == Some(run));
        if !was_given && t.category == Category::InProgress && !t.has_expired(tx.now()) {
            pass_on(tx, t, None)?;
        }
    }
    Ok(())
}
/// Lets the clock run on, or leaves the hold to another pause. Call as the system.
pub fn resume_hold(tx: &mut Tx, id: &str, next: Option<&str>) -> Result<(), Fault> {
    let mut t = load(tx, id)?;
    let now = tx.now();
    let Some(h) = t.hold.as_mut() else { return Ok(()) };
    let Some(p) = h.paused.take() else { return Ok(()) };
    match next {
        Some(by) => h.paused = Some(PausedHold { by: by.into(), ..p }),
        None => h.until = p.left.map(|left| now.saturating_add(left)),
    }
    tx.put(&t)?;
    watch(tx, &t)
}

/// Any sign of life from the holder keeps the hold (TKT-12).
pub fn sign_of_life(tx: &mut Tx, t: &mut Ticket) {
    // The clock stands still, and goes on with what was left.
    if t.hold.as_ref().is_some_and(|h| h.paused.is_some()) {
        return;
    }
    if let Some(h) = t.hold.clone().filter(|h| h.holder == tx.actor().member)
        && let Ok(l) = lease::renew(&Some(h.lease()), &h.holder, h.epoch, tx.now(), h.duration())
    {
        t.hold = Some(h.moved(l, h.length));
    }
}
