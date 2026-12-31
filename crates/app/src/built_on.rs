//! What agents did with the answer to a question. If somebody changes that answer, work that is still going on
//! hears of it (see `asks`), but what is handed in or finished stands on the old one. Whoever changes it can send
//! that back in the same step, and whoever looks at it sees that an answer was changed since.

use ::chat::decisions::BuiltOn;
use ::chat::model::Decision;
use kernel::*;
use tickets::given::{self, Give, GiveIn};
use tickets::model::{Category, Ticket, subject};
use tickets::work::{Reopen, ReopenIn, reopen};

/// A ticket with more decisions than this tells no story any more.
const LOOK: usize = 100;

/// The answers that this one took the place of, the latest first.
fn earlier(v: &View, d: &Decision) -> Result<Vec<Decision>, Fault> {
    let (mut all, mut next) = (vec![], d.instead_of.clone());
    while let Some(id) = next {
        let Some(old) = v.get::<Decision>(&id)? else { break };
        next = old.instead_of.clone();
        all.push(old);
    }
    Ok(all)
}
fn before(d: &Decision, at: u64) -> bool {
    d.chosen.is_some() && d.closed_at.is_some_and(|c| c <= at)
}
/// When its agent said that it is done, or when it was finished. Nothing if someone still works on it.
fn over(v: &View, t: &Ticket) -> Result<Option<u64>, Fault> {
    if given::is_handed_in(v, t)? {
        return Ok(v.as_system("only when its agent stopped", |v| given::of(v, &t.id))?.and_then(|g| g.ended));
    }
    Ok(t.closed_at.filter(|_| t.category == Category::Done))
}

/// What agents handed in or finished after this question had an answer, as far as the reader may send it back.
pub fn of(v: &View, d: &Decision) -> Result<Vec<BuiltOn>, Fault> {
    if d.chosen.is_none() || d.replaced_by.is_some() {
        return Ok(vec![]);
    }
    let old = earlier(v, d)?;
    let first = old.last().unwrap_or(d);
    let mut all = vec![];
    for id in d.about.iter().filter_map(|a| a.strip_prefix("ticket:")) {
        let Some(t) = v.get::<Ticket>(&id.to_owned())?.map(|t| t.at(v.now())) else { continue };
        if v.level(&t.scope())? < Level::Write || !over(v, &t)?.is_some_and(|at| before(first, at)) {
            continue;
        }
        let finished = t.category == Category::Done;
        let agent = v.as_system("only which agent worked on a ticket that they may give out", |v| {
            // Once a person finished it, only the question still says whose work it was.
            let who = match given::of(v, &t.id)?.filter(|_| !finished) {
                Some(g) => g.agent,
                None => first.asked_by.member.clone(),
            };
            Ok(v.get::<Member>(&who)?.filter(|m| m.is_agent() && m.active).map(|m| m.id))
        })?;
        if let Some(agent) = agent {
            all.push(BuiltOn { ticket: t.subject(), agent: format!("member:{agent}"), finished });
        }
    }
    Ok(all)
}

/// Gives it to the same agents again, which read first what the answer is now.
pub fn send_back(tx: &mut Tx, new: &Decision, all: Vec<BuiltOn>) -> Result<(), Fault> {
    let answer = new.chosen.and_then(|c| new.options.get(c)).map(|o| o.label.as_str()).unwrap_or_default();
    let mut why = format!("The answer to \"{}\" was changed. It is now: {answer}.", new.question);
    if !new.comment.is_empty() {
        why = format!("{why} {}", new.comment);
    }
    let why = ::chat::text::excerpt(&why, 1900);
    // A program that may only change answers does not start agents by it.
    let me = tx.actor().clone();
    tx.may_do(&me, Give::NAME)?;
    if all.iter().any(|b| b.finished) {
        tx.may_do(&me, Reopen::NAME)?;
    }
    for b in all {
        let ticket = b.ticket.trim_start_matches("ticket:").to_owned();
        let agent = b.agent.trim_start_matches("member:").to_owned();
        let mut say = Some(why.clone());
        if b.finished {
            reopen(tx, ReopenIn { ticket: ticket.clone(), why: say.take(), same_agent: false })?;
        }
        Give::run(tx, GiveIn { ticket, agent, more: vec![], why: say })?;
    }
    Ok(())
}

/// The decisions about this ticket whose answer was changed after the work on it was over.
pub fn changed(v: &View, t: &Ticket) -> Result<Vec<String>, Fault> {
    let Some(at) = over(v, t)? else { return Ok(vec![]) };
    let label = |d: &Decision| d.chosen.and_then(|c| d.options.get(c)).map(|o| o.label.clone());
    let mut all = vec![];
    for d in v.by::<Decision>("about", &(subject(&t.id),), None, LOOK)?.items {
        if d.chosen.is_none() || d.replaced_by.is_some() || d.instead_of.is_none() || before(&d, at) {
            continue;
        }
        let was = earlier(v, &d)?.into_iter().find(|o| before(o, at));
        // Whoever came back to the first answer changed nothing for this work.
        if was.is_some_and(|o| label(&o) != label(&d) || o.comment != d.comment) {
            all.push(d.subject());
        }
    }
    Ok(all)
}
