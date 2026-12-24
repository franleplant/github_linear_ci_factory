//! Decisions: a question with options, asked where people talk, that work can wait on (LIFE-6,
//! CHAT-9, FAC-8, TKT-6). The rule is `rules::decision`.

use crate::asking::{self, Before};
use crate::holding;
use crate::messages::{New, became, post, touch};
use crate::model::*;
use crate::objects::{Objects, Serves};
use crate::reading::{author, operation};
use crate::spot::{self, me, save};
use crate::standing::{self, Offer};
use kernel::op::RefusalCode;
use kernel::tx::Page;
use kernel::*;
use rules::decision::{self as rule, Answerer, Refused};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::marker::PhantomData;

/// The timer that notices a deadline.
pub const DEADLINE: &str = "decisions.deadline";

#[derive(Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct AskIn {
    /// Where to ask: `channel:…`, `thread:…`, or the object it is about, such as `ticket:k3f9`.
    pub conversation: String,
    pub question: String,
    /// 2 to 9 options.
    pub options: Vec<PollChoice>,
    /// The option you would take, counted from 0.
    #[serde(default)]
    pub recommended: Option<usize>,
    /// Where you looked for the answer first, and what it said, one sentence each. An object such as
    /// `ticket:k3f9` becomes a link. An agent should always say this.
    #[serde(default)]
    pub looked_up: Vec<String>,
    /// Members who should answer. With nobody named, anyone with write access can.
    #[serde(default)]
    pub ask: Vec<String>,
    /// Only a person can answer, with their own sign-in.
    #[serde(default)]
    pub needs_person: bool,
    /// Milliseconds since 1970.
    #[serde(default)]
    pub deadline: Option<u64>,
    /// What happens when nobody answers in time.
    #[serde(default)]
    pub on_silence: Silence,
    /// What the answer affects, such as `ticket:k3f9`.
    #[serde(default)]
    pub about: Vec<String>,
    /// An earlier decision that this one replaces.
    #[serde(default)]
    pub instead_of: Option<String>,
    /// Ask in reply to this message, which then links to the decision.
    #[serde(default)]
    pub from_message: Option<String>,
}

/// Asks as `who`. A step of a run gives its name, so that the answer finds its way back. `tell`
/// are those who hear of it although it is not asked of them by name.
pub fn ask<O: Objects>(
    tx: &mut Tx,
    who: &Actor,
    i: AskIn,
    step: Option<String>,
    tell: &[String],
) -> Result<Decision, Fault> {
    let question = i.question.trim().to_owned();
    if question.is_empty() || question.chars().count() > 2000 {
        return Err(Fault::invalid("A question has 1 to 2000 characters."));
    }
    if !(2..=9).contains(&i.options.len()) || i.options.iter().any(|o| o.label.trim().is_empty() || o.label.len() > 200)
    {
        return Err(Fault::invalid("A decision has 2 to 9 options, each with a short label."));
    }
    if i.recommended.is_some_and(|r| r >= i.options.len()) {
        return Err(Fault::invalid("The recommended option is not one of the options. They are counted from 0."));
    }
    let looked_up: Vec<String> = i.looked_up.iter().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect();
    if looked_up.len() > 10 || looked_up.iter().any(|l| l.chars().count() > 500) {
        return Err(Fault::invalid("Say what you looked up in at most 10 parts of 500 characters each."));
    }
    if let Silence::Take(option) = i.on_silence {
        let approves: Vec<bool> = i.options.iter().map(|o| o.approves).collect();
        if !rule::may_be_default(&approves, option) {
            return Err(Fault::invalid(
                "When nobody answers, an option that approves something cannot be taken. Choose one that needs no approval, or wait or stop.",
            ));
        }
        if i.deadline.is_none() {
            return Err(Fault::invalid("Set a deadline too, or nobody knows when the option is taken."));
        }
    }
    if i.deadline.is_some_and(|d| d <= tx.now()) {
        return Err(Fault::invalid("The deadline has to be in the future."));
    }
    let s = spot::spot::<O>(tx, who, &i.conversation)?;
    for m in &i.ask {
        if tx.level_for(&Actor::member(m, "system"), &s.place)? < Level::Read {
            return Err(Fault::invalid(format!(
                "{} cannot read this conversation, so they could not answer. Ask where they can.",
                author(tx, m)?.name
            )));
        }
    }
    let about: Vec<String> = i.about.iter().filter(|a| crate::text::is_object(a)).cloned().collect();
    if about.len() != i.about.len() || about.len() > 20 {
        return Err(Fault::invalid("What it is about is up to 20 objects, each written like ticket:k3f9."));
    }
    let (mut asked_again, mut by_person) = (false, None);
    if let Some(old) = &i.instead_of {
        let old = spot::decision(tx, old)?.ok_or_else(|| Fault::not_found("such earlier decision"))?;
        by_person = (author(tx, &who.member)?.kind == MemberKind::Person).then_some(old.would);
        asked_again = old.asked_again || by_person.is_some();
    }
    let would = standing::would(tx, who, &i.options)?;
    if let Some(before) = by_person {
        standing::asked_again(tx, &[before, would.clone()].concat())?;
    }
    let question_is = standing::Question {
        place: &s.place,
        ask: &i.ask,
        run: who.run.as_deref(),
        options: &i.options,
        would: &would,
        needs_person: i.needs_person,
        asked_again,
    };
    let settled = standing::settles::<O>(tx, &question_is)?;
    let id = tx.new_id();
    // Nobody has to look at what is settled already.
    let hear = if settled.is_some() { Vec::new() } else { [&i.ask, tell].concat() };
    let new = New { text: question.clone(), decision: Some(id.clone()), tell: hear, ..New::default() };
    let m = post::<O>(tx, who, &i.conversation, new)?.message;
    let mut about = about;
    if s.channel.is_none() && !about.contains(&s.id) {
        about.push(s.id.clone());
    }
    let mut d = Decision {
        id,
        question,
        options: i.options,
        recommended: i.recommended,
        looked_up,
        ask: i.ask,
        told: tell.to_vec(),
        needs_person: i.needs_person,
        deadline: i.deadline,
        on_silence: i.on_silence,
        asked_by: who.author(),
        asked_at: tx.now(),
        conversation: m.conversation.clone(),
        message: m.id.clone(),
        place: s.place.clone(),
        about,
        run: who.run.clone(),
        step,
        workflow: who
            .run
            .as_deref()
            .map(|r| tx.as_system("which workflow asks", |v| O::workflow(v, r)))
            .transpose()?
            .flatten(),
        instead_of: i.instead_of,
        asked_again,
        would,
        settled: None,
        taken: None,
        handed: Vec::new(),
        state: Outcome::Open,
        chosen: None,
        closed_by: None,
        closed_at: None,
        comment: String::new(),
    };
    save(tx, &d)?;
    if let Some(due) = d.deadline {
        tx.at(DEADLINE, &d.place, json!({ "decision": d.id }), due)?;
    }
    if d.ask.is_empty() && settled.is_none() {
        tx.at(holding::MOVE_ON, &d.place, json!({ "decision": d.id }), tx.now().saturating_add(holding::WAIT))?;
    }
    let ask = if settled.is_some() { Vec::new() } else { d.ask.clone() };
    let e = DecisionAsked { decision: d.id.clone(), about: d.about.clone(), ask, run: d.run.clone() };
    tx.emit(&d.place, &d.subject(), &e)?;
    if let Some((option, by)) = settled {
        standing::used::<O>(tx, &d, option, &by)?;
        (d.state, d.chosen, d.settled) = (Outcome::Answered, Some(option), Some(by));
        d.closed_at = Some(tx.now());
        answered(tx, &d, option)?;
    }
    if let Some(from) = i.from_message {
        let mut from = spot::message(tx, &from)?;
        became(tx, &mut from, d.subject())?;
    }
    Ok(d)
}

operation!(Ask: AskIn => Decision, "decisions.ask", "Ask for a decision", "Asks a question with options where people talk. Say what happens for each option, which you recommend, and what happens if nobody answers in time.");
impl<O: Objects> Command for Ask<O> {
    fn run(tx: &mut Tx, i: AskIn) -> Result<Decision, Fault> {
        me(tx)?;
        let who = tx.actor().clone();
        ask::<O>(tx, &who, i, None, &[])
    }
}

pub(crate) fn answerer(v: &View, d: &Decision) -> Result<Answerer, Fault> {
    let my = &v.actor().member;
    Ok(Answerer {
        level: v.level(&d.place)?,
        named: match d.ask.is_empty() {
            true => None,
            false => Some(d.ask.contains(my) || holding::stands_in_for(v, d, my)?),
        },
        in_person: v.actor().in_person,
    })
}
/// Whether to offer the options to the actor. One that needs a person is offered, because they
/// can confirm it.
pub fn may_answer(v: &View, d: &Decision) -> Result<bool, Fault> {
    let who = Answerer { in_person: true, ..answerer(v, d)? };
    let known = !v.actor().member.is_empty();
    Ok(known && rule::answer(d.rule(), d.deadline, v.now(), d.options.len(), 0, d.needs_person, who).is_ok())
}

pub(crate) fn decision(v: &View, id: &str) -> Result<Decision, Fault> {
    spot::decision(v, id)?.ok_or_else(|| Fault::not_found("such decision"))
}

/// Tells later comers how it ended.
pub(crate) fn over(v: &View, d: &Decision) -> Result<Fault, Fault> {
    let option = d.chosen.and_then(|c| d.options.get(c)).map_or("nothing", |o| o.label.as_str());
    let how = match d.state {
        Outcome::Answered if d.settled.is_some() => {
            format!("A standing answer already settled this with \"{option}\".")
        }
        Outcome::Answered => {
            let who = d.closed_by.as_ref().map_or("", |c| &c.member);
            format!("{} already answered this with \"{option}\". Only the first answer counts.", author(v, who)?.name)
        }
        Outcome::Expired => "The deadline passed, so this can no longer be answered.".into(),
        _ => "This was withdrawn, because it is no longer needed.".into(),
    };
    Ok(Fault::conflict(format!("{how} To change it, ask a new decision that replaces this one."))
        .with(json!({ "decision": d })))
}

operation!(Answer: AnswerIn => Decision, "decisions.answer", "Answer", "Chooses an option of an open decision. Only the first answer counts, and it cannot be changed.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AnswerIn {
    pub decision: String,
    /// Counted from 0.
    pub option: usize,
    /// Why, for whoever reads it later.
    #[serde(default)]
    pub comment: String,
}
impl<O: Objects> Command for Answer<O> {
    fn run(tx: &mut Tx, i: AnswerIn) -> Result<Decision, Fault> {
        me(tx)?;
        let mut d = decision(tx, &i.decision)?;
        let who = answerer(tx, &d)?;
        match rule::answer(d.rule(), d.deadline, tx.now(), d.options.len(), i.option, d.needs_person, who) {
            Ok(_) => {}
            Err(Refused::Closed) => return Err(over(tx, &d)?),
            Err(Refused::NoSuchOption) => {
                return Err(Fault::invalid(format!("Choose an option from 0 to {}.", d.options.len() - 1)));
            }
            Err(Refused::NotAsked) => {
                return Err(Fault::refuse(
                    RefusalCode::Forbidden,
                    "This was asked of others by name, so only they can answer.",
                ));
            }
            Err(Refused::NeedsWrite) => spot::needs(tx, tx.actor(), &d.place, Level::Write)?,
            Err(Refused::NeedsPerson) => return Err(Fault::needs_person()),
        }
        if i.comment.chars().count() > 2000 {
            return Err(Fault::invalid("A comment has at most 2000 characters."));
        }
        (d.state, d.chosen, d.comment) = (Outcome::Answered, Some(i.option), i.comment.trim().to_owned());
        (d.closed_by, d.closed_at) = (Some(tx.actor().author()), Some(tx.now()));
        standing::allowed_by_hand::<O>(tx, &d, i.option)?;
        answered(tx, &d, i.option)?;
        Ok(d)
    }
}
fn answered(tx: &mut Tx, d: &Decision, option: usize) -> Result<(), Fault> {
    close(tx, d)?;
    let e = DecisionAnswered {
        decision: d.id.clone(),
        about: d.about.clone(),
        option,
        run: d.run.clone(),
        step: d.step.clone(),
        standing: d.settled.as_ref().map(|s| s.answer.clone()),
    };
    tx.emit(&d.place, &d.subject(), &e)
}

fn close(tx: &mut Tx, d: &Decision) -> Result<(), Fault> {
    save(tx, d)?;
    match tx.as_system("the message shows the outcome", |tx| spot::message_by_id(tx, &d.message))? {
        Some(mut m) => touch(tx, &mut m),
        None => Ok(()),
    }
}

/// The questions of a run that nobody answered yet.
pub fn open_of_run(tx: &mut Tx, run: &str) -> Result<Vec<String>, Fault> {
    let all = tx.as_system("only to find them", |tx| tx.by::<Decision>("run", &(run,), None, usize::MAX))?.items;
    Ok(all.into_iter().map(|d| d.at(tx.now())).filter(|d| d.state == Outcome::Open).map(|d| d.id).collect())
}
/// Withdraws one for the system: whatever asked goes on without it.
pub fn no_longer_needed(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    match tx.get::<Decision>(&id.to_owned())?.map(|d| d.at(tx.now())) {
        Some(d) if d.state == Outcome::Open => withdraw(tx, d, None).map(|_| ()),
        _ => Ok(()),
    }
}
/// Withdraws a decision for the system: the run that asked has ended (LIFE-6), or only the step.
pub fn withdraw_for_run(tx: &mut Tx, run: &str, step: Option<&str>) -> Result<(), Fault> {
    let open = tx.as_system("the run has ended", |tx| tx.by::<Decision>("run", &(run,), None, usize::MAX))?;
    for d in open.items {
        let d = d.at(tx.now());
        if d.state == Outcome::Open && (step.is_none() || d.step.as_deref() == step) {
            withdraw(tx, d, None)?;
        }
    }
    Ok(())
}
/// Questions that a member asked and nobody answered yet.
pub fn asked_by(v: &View, member: &str) -> Result<Vec<Decision>, Fault> {
    let open = v.by::<Decision>("state", &(false,), None, usize::MAX)?.items;
    let open = open.into_iter().map(|d| d.at(v.now()));
    Ok(open.filter(|d| d.state == Outcome::Open && d.asked_by.member == member).collect())
}
/// Whoever asked is gone, so nobody waits for the answer. Call as the system.
pub fn withdraw_for_member(tx: &mut Tx, member: &str) -> Result<(), Fault> {
    for d in asked_by(tx, member)? {
        withdraw(tx, d, None)?;
    }
    Ok(())
}
fn withdraw(tx: &mut Tx, mut d: Decision, by: Option<Author>) -> Result<Decision, Fault> {
    (d.state, d.closed_by, d.closed_at) = (Outcome::Withdrawn, by, Some(tx.now()));
    close(tx, &d)?;
    let e =
        DecisionWithdrawn { decision: d.id.clone(), about: d.about.clone(), run: d.run.clone(), step: d.step.clone() };
    tx.emit(&d.place, &d.subject(), &e)?;
    Ok(d)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichDecision {
    pub decision: String,
}
operation!(Withdraw: WhichDecision => Decision, "decisions.withdraw", "Withdraw", "Closes a decision you asked for that is no longer needed.");
impl<O: Objects> Command for Withdraw<O> {
    fn run(tx: &mut Tx, i: WhichDecision) -> Result<Decision, Fault> {
        let my = me(tx)?;
        let d = decision(tx, &i.decision)?;
        if d.asked_by.member != my {
            return Err(Fault::refuse(RefusalCode::Forbidden, "Only whoever asked can withdraw a decision."));
        }
        if rule::withdraw(d.rule(), d.deadline, tx.now()).is_err() {
            return Err(over(tx, &d)?);
        }
        let by = tx.actor().author();
        withdraw(tx, d, Some(by))
    }
}

/// Announces that a deadline passed. The decision has counted as expired since that moment.
pub fn on_deadline(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["decision"].as_str().unwrap_or_default().to_owned();
    let Some(stored) = tx.get::<Decision>(&id)? else { return Ok(()) };
    let was = stored.state;
    let d = stored.at(tx.now());
    if was != Outcome::Open || d.state != Outcome::Expired {
        return Ok(());
    }
    close(tx, &d)?;
    let e = DecisionExpired {
        decision: d.id.clone(),
        about: d.about.clone(),
        option: d.chosen,
        stop: d.on_silence == Silence::Stop,
        run: d.run.clone(),
        step: d.step.clone(),
    };
    tx.emit(&d.place, &d.subject(), &e)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DecisionOut {
    pub decision: Decision,
    /// Whether you can answer it now.
    pub can_answer: bool,
    pub asked_by: crate::reading::Writer,
    pub closed_by: Option<crate::reading::Writer>,
    /// What it is for, and what waits for an answer.
    #[serde(rename = "for")]
    pub serves: Serves,
    /// Who has it now: whoever took it, or else those it was asked of, or who stands in for them.
    /// Empty if anyone who can write may answer, and once it is over.
    pub waits_for: Vec<crate::reading::Writer>,
    /// What people decided earlier about nearly the same question, where both you and whoever asks
    /// can read it. Only for one question that is still open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decided_before: Vec<Before>,
    /// Whose standing answer settled it, if one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_by: Option<crate::reading::Writer>,
    /// You have answered this kind of question the same way several times. This would settle it from
    /// now on. Set it with `decisions.set_standing`, with these limits or your own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<Offer>,
}
fn out<O: Objects>(v: &View, d: Decision) -> Result<DecisionOut, Fault> {
    Ok(DecisionOut {
        settled_by: d.settled.as_ref().map(|s| author(v, &s.set_by)).transpose()?,
        offer: standing::offer::<O>(v, &d)?,
        decided_before: Vec::new(),
        can_answer: may_answer(v, &d)?,
        asked_by: author(v, &d.asked_by.member)?,
        closed_by: d.closed_by.as_ref().map(|c| author(v, &c.member)).transpose()?,
        serves: O::serves(v, &d)?,
        waits_for: holding::waits_for(v, &d)?.iter().map(|m| author(v, m)).collect::<Result<_, _>>()?,
        decision: d,
    })
}
operation!(GetDecision: WhichDecision => DecisionOut, "decisions.get", "Decision", "A decision, its options, the ticket and goal it is for, what waits for it, and how it ended.");
impl<O: Objects> Query for GetDecision<O> {
    fn run(v: &View, i: WhichDecision) -> Result<DecisionOut, Fault> {
        let d = decision(v, &i.decision)?;
        let before = asking::before(v, &d)?;
        Ok(DecisionOut { decided_before: before, ..out::<O>(v, d)? })
    }
}

operation!(Decisions: DecisionsIn => Page<DecisionOut>, "decisions.list", "Decisions", "Decisions you can see, newest first: those still open, those waiting on you, or those about an object.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DecisionsIn {
    /// Only those that name you.
    #[serde(default)]
    pub mine: bool,
    /// Only those that affect this object, such as `ticket:k3f9`, open or not.
    #[serde(default)]
    pub about: Option<String>,
    /// Only those that this standing answer settled.
    #[serde(default)]
    pub standing: Option<String>,
    /// Only those that this agent, person or workflow asked, such as `member:k3f9` or `workflow:k3f9`,
    /// open or not.
    #[serde(default)]
    pub by: Option<String>,
    /// Those that are over, instead of those still open.
    #[serde(default)]
    pub closed: bool,
    /// Only those with all of these words in the question, an option or the comment.
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}
impl<O: Objects> Query for Decisions<O> {
    fn run(v: &View, i: DecisionsIn) -> Result<Page<DecisionOut>, Fault> {
        let my = me(v)?;
        let after = i.after.as_deref();
        let page = match (&i.standing, &i.about, &i.by) {
            (Some(s), ..) => v.by::<Decision>("settled", &(s,), after, 50)?,
            (None, Some(a), _) => v.by::<Decision>("about", &(a,), after, 50)?,
            (None, None, Some(by)) => v.by::<Decision>("asker", &(by,), after, 50)?,
            (None, None, None) if i.mine => v.by::<Decision>("asked", &(&my,), after, 50)?,
            (None, None, None) => v.by::<Decision>("state", &(i.closed,), after, 50)?,
        };
        let any = i.about.is_some() || i.standing.is_some() || i.by.is_some();
        let wanted = crate::text::words(i.text.as_deref().unwrap_or_default());
        let mut items = Vec::new();
        for d in page.items {
            let d = d.at(v.now());
            // One whose deadline passed is still filed under open until the timer has rung.
            if (!any && (d.state == Outcome::Open) == i.closed) || !spot::reads(v, &d)? {
                continue;
            }
            let labels: Vec<&str> = d.options.iter().map(|o| o.label.as_str()).collect();
            let has = crate::text::words(&format!("{} {} {}", d.question, labels.join(" "), d.comment));
            if wanted.is_subset(&has) {
                items.push(out::<O>(v, d)?);
            }
        }
        Ok(Page { items, next: page.next })
    }
}
