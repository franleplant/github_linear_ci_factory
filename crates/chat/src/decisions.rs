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
    /// Members who should answer. With nobody named, anyone with write access can. If an agent that works elsewhere
    /// names nobody, whoever wrote the ticket is asked first, and then whoever gave it out or answers for the agent.
    #[serde(default)]
    pub ask: Vec<String>,
    /// Members who are asked too if none of those in `ask` answered or took it within four hours.
    #[serde(default)]
    pub or_else: Vec<String>,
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

/// The step of a run that asks.
#[derive(Default)]
pub struct ByStep {
    /// So that the answer finds its way back.
    pub name: String,
    pub case: Option<String>,
    pub found: Vec<Finding>,
}

/// Asks as `who`, for a step of a run if one is given. `tell`
/// are those who hear of it although it is not asked of them by name.
pub fn ask<O: Objects>(
    tx: &mut Tx,
    who: &Actor,
    i: AskIn,
    step: Option<ByStep>,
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
    let mut earlier = None;
    if let Some(old) = &i.instead_of {
        let old = spot::decision(tx, old)?.ok_or_else(|| Fault::not_found("such earlier decision"))?;
        earlier = Some(old.clone());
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
    let (step, case, found) = step.map_or_else(Default::default, |s| (Some(s.name), s.case, s.found));
    let id = tx.new_id();
    // An agent with a run here is told there.
    let elsewhere = who.run.is_none() && settled.is_none() && author(tx, &who.member)?.kind == MemberKind::Agent;
    let mut about = about;
    if s.channel.is_none() && !about.contains(&s.id) {
        about.push(s.id.clone());
    }
    // It names nobody, and nobody would see that it waits. Whoever else may answer still can.
    let (mut tell, mut or_else) = (tell.to_vec(), i.or_else);
    if elsewhere && i.ask.is_empty() && tell.is_empty() {
        let means = !i.needs_person && i.options.iter().all(|o| !o.approves && o.does.is_none());
        let (first, then) = tx.as_system("whom a question is for", |tx| O::whom(tx, &who.member, &about, means))?;
        let may = |m: &String| {
            Ok::<_, Fault>(tx.level_for(&Actor::member(m, "system"), &s.place)? >= Level::Write && *m != who.member)
        };
        for m in first {
            if may(&m)? {
                tell.push(m);
            }
        }
        for m in then {
            if may(&m)? && !tell.contains(&m) {
                or_else.push(m);
            }
        }
        if tell.is_empty() {
            tell = std::mem::take(&mut or_else);
        }
    }
    // Nobody has to look at what is settled already.
    let hear = if settled.is_some() { Vec::new() } else { [i.ask.as_slice(), &tell].concat() };
    // Asking again what came from outside does not make it the words of whoever asks now.
    let first =
        earlier.as_ref().map(|d| tx.as_system("only where it came from", |tx| spot::message_by_id(tx, &d.message)));
    let origin = match first.transpose()?.flatten() {
        Some(m) => Some(tx.origin(&s.place, &[&question], Some(&m.origin))?),
        None => None,
    };
    let new = New { text: question.clone(), decision: Some(id.clone()), tell: hear, origin, ..New::default() };
    let m = post::<O>(tx, who, &i.conversation, new)?.message;
    let mut d = Decision {
        id,
        question,
        options: i.options,
        recommended: i.recommended,
        looked_up,
        ask: i.ask,
        or_else,
        told: tell,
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
        case,
        found,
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
        replaced_by: None,
        hears: elsewhere.then(|| who.member.clone()),
        heard_at: None,
    };
    save(tx, &d)?;
    if let Some(mut old) = earlier {
        old.replaced_by = Some(d.id.clone());
        save(tx, &old)?;
    }
    if let Some(due) = d.deadline {
        tx.at(DEADLINE, &d.place, json!({ "decision": d.id }), due)?;
    }
    if (d.ask.is_empty() || !d.or_else.is_empty()) && settled.is_none() {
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

operation!(Ask: AskIn => Decision, "decisions.ask", "Ask for a decision", "Asks a question with options where people talk. Say what happens for each option, which you recommend, and what happens if nobody answers in time. Go on with what does not depend on it. An agent is told the answer with the next thing it does here over MCP, or finds it with `decisions.answers`.");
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
    Ok(Fault::conflict(format!("{how} To decide differently, use decisions.change.")).with(json!({ "decision": d })))
}

operation!(Answer: AnswerIn => Decision, "decisions.answer", "Answer", "Chooses an option of an open decision, or answers in your own words. Only the first answer counts. To decide differently later, use `decisions.change`.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AnswerIn {
    pub decision: String,
    /// Counted from 0.
    pub option: usize,
    /// Why, for whoever reads it later.
    #[serde(default)]
    pub comment: String,
    /// If none of the options fits: the answer in your own words, up to 200 characters. It becomes one more
    /// option, so `option` is then their number, such as 2 where there are two.
    #[serde(default)]
    pub own_words: Option<String>,
}
/// A workflow only knows how to go on from its own options, and an approval is of what is written.
pub fn takes_own_words(d: &Decision) -> bool {
    d.step.is_none() && !d.needs_person && !d.options.iter().any(|o| o.approves)
}
/// Adds what they said themselves to the options, unless the question can only take one of its own.
pub(crate) fn add_own(d: &mut Decision, option: usize, words: Option<&str>) -> Result<(), Fault> {
    let Some(words) = words.map(str::trim).filter(|w| !w.is_empty()) else { return Ok(()) };
    if !takes_own_words(d) {
        return Err(Fault::invalid(match d.step {
            Some(_) => "A workflow asks this, and it only knows how to go on from its own options. Choose one of them.",
            None => {
                "This approves something exactly as it is written, or needs a person to confirm it. Choose one of its options, and say more in the comment."
            }
        }));
    }
    if words.chars().count() > 200 {
        return Err(Fault::invalid("Say it in at most 200 characters, and the rest in the comment."));
    }
    if option != d.options.len() {
        return Err(Fault::invalid(format!(
            "Your own words are one more option, so its number is {}.",
            d.options.len()
        )));
    }
    d.options.push(PollChoice {
        label: words.to_owned(),
        consequence: String::new(),
        approves: false,
        own_words: true,
        does: None,
    });
    Ok(())
}
impl<O: Objects> Command for Answer<O> {
    fn run(tx: &mut Tx, i: AnswerIn) -> Result<Decision, Fault> {
        me(tx)?;
        let d = decision(tx, &i.decision)?;
        give::<O>(tx, d, i.option, i.own_words.as_deref(), &i.comment)
    }
}
/// Answers an open one as the actor, if they may.
fn give<O: Objects>(
    tx: &mut Tx,
    mut d: Decision,
    option: usize,
    own_words: Option<&str>,
    comment: &str,
) -> Result<Decision, Fault> {
    if rule::at(d.rule(), d.deadline, tx.now()) == rule::State::Open {
        add_own(&mut d, option, own_words)?;
    }
    let who = answerer(tx, &d)?;
    match rule::answer(d.rule(), d.deadline, tx.now(), d.options.len(), option, d.needs_person, who) {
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
    if comment.chars().count() > 2000 {
        return Err(Fault::invalid("A comment has at most 2000 characters."));
    }
    (d.state, d.chosen, d.comment) = (Outcome::Answered, Some(option), comment.trim().to_owned());
    (d.closed_by, d.closed_at) = (Some(tx.actor().author()), Some(tx.now()));
    standing::allowed_by_hand::<O>(tx, &d, option)?;
    answered(tx, &d, option)?;
    Ok(d)
}

/// Work of an agent that is over and was done with the answer to a question.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BuiltOn {
    /// Such as `ticket:k3f9`.
    pub ticket: String,
    /// The agent that did it, or that asked, such as `member:k3f9`.
    pub agent: String,
    /// The ticket is finished. Otherwise its agent says that it is done, and nobody has looked yet.
    pub finished: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChangeAnswerIn {
    pub decision: String,
    /// Counted from 0.
    pub option: usize,
    /// Why, for whoever reads it later.
    #[serde(default)]
    pub comment: String,
    /// If none of the options fits: the answer in your own words, up to 200 characters. It becomes one more
    /// option, so `option` is then their number, such as 2 where there are two.
    #[serde(default)]
    pub own_words: Option<String>,
    /// Also send back what agents handed in or finished with the earlier answer, listed in `built_on` of the
    /// decision. Each ticket goes to its agent again, which reads the new answer first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub send_back: bool,
}
operation!(Change: ChangeAnswerIn => Decision, "decisions.change", "Change the answer", "Decides differently what was already answered. The first answer stays on record, and a new decision that replaces it has the new answer. Whoever asked is told. What they did meanwhile is not taken back. With `send_back`, agents do again what they finished with the earlier answer.");
impl<O: Objects> Command for Change<O> {
    fn run(tx: &mut Tx, i: ChangeAnswerIn) -> Result<Decision, Fault> {
        let my = me(tx)?;
        let old = decision(tx, &i.decision)?.at(tx.now());
        may_change(&old)?;
        // Whoever answers now has to be able to answer the first one, had it stayed open.
        let mut as_open = Decision { state: Outcome::Open, deadline: None, chosen: None, ..old.clone() };
        let who = answerer(tx, &as_open)?;
        add_own(&mut as_open, i.option, i.own_words.as_deref())?;
        if rule::answer(rule::State::Open, None, tx.now(), as_open.options.len(), i.option, false, who).is_err() {
            return Err(Fault::invalid(format!(
                "Only someone who could have answered this can change it, and to an option from 0 to {}.",
                old.options.len() - 1
            )));
        }
        if old.chosen == Some(i.option) && old.comment == i.comment.trim() {
            return Err(Fault::conflict("That is the answer already."));
        }
        let again = if i.send_back { O::built_on(tx, &old)? } else { vec![] };
        if i.send_back && again.is_empty() {
            return Err(Fault::conflict(
                "Nothing that you could send back was finished with this answer. Leave out `send_back` to change the answer alone.",
            ));
        }
        let hears = old.hears.clone().unwrap_or_else(|| old.asked_by.member.clone());
        let input = AskIn {
            conversation: old.conversation.clone(),
            question: old.question.clone(),
            options: old.options.clone(),
            recommended: old.recommended,
            ask: vec![my],
            about: old.about.clone(),
            instead_of: Some(old.id.clone()),
            ..AskIn::default()
        };
        let by = tx.actor().clone();
        let mut new = ask::<O>(tx, &by, input, None, &[])?;
        // Whoever asked is told only what holds now.
        if let Some(mut old) = spot::decision(tx, &old.id)?.filter(|d| d.hears.is_some() && d.heard_at.is_none()) {
            old.hears = None;
            save(tx, &old)?;
        }
        new.hears = Some(hears).filter(|m| *m != by.member);
        let new = give::<O>(tx, new, i.option, i.own_words.as_deref(), &i.comment)?;
        if !again.is_empty() {
            O::send_back(tx, &new, again)?;
        }
        Ok(new)
    }
}
/// Whether an answer can still be changed by whoever asks.
pub fn can_change(v: &View, d: &Decision) -> Result<bool, Fault> {
    Ok(may_change(d).is_ok() && may_answer(v, &Decision { state: Outcome::Open, deadline: None, ..d.clone() })?)
}
fn may_change(d: &Decision) -> Result<(), Fault> {
    let why = match d.state {
        Outcome::Open => "Nobody has answered this yet. Answer it with decisions.answer.",
        Outcome::Withdrawn => "This was withdrawn, so there is no answer to change.",
        _ if d.replaced_by.is_some() => {
            let new = d.replaced_by.as_deref().unwrap_or_default();
            return Err(Fault::conflict("Another decision replaces this one already. Change that one.")
                .with(json!({ "decision": new })));
        }
        _ if !takes_own_words(d) => {
            "This let something happen exactly once, or a workflow went on from it, so it cannot be changed afterwards. Look at what came of it, and take that back."
        }
        _ => return Ok(()),
    };
    Err(Fault::conflict(why))
}

/// How a question of yours ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AnswerToYou {
    pub decision: String,
    pub question: String,
    /// The option that holds now. Absent if nobody answered in time and nothing was to be taken then.
    pub answer: Option<String>,
    /// They said this themselves, because none of your options fit. It can be a question to you.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_words: bool,
    /// What they added.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    /// The name of whoever answered. Absent if nobody did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered_by: Option<String>,
    /// You were given this answer before, and it no longer holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead_of: Option<String>,
    /// What it is about, such as `ticket:k3f9`.
    pub about: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AnswersToYou {
    pub items: Vec<AnswerToYou>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct NoInput {}
fn untold(v: &View, my: &str) -> Result<Vec<Decision>, Fault> {
    let mut all = Vec::new();
    for d in v.by::<Decision>("untold", &(my,), None, 50)?.items {
        if matches!(d.state, Outcome::Answered | Outcome::Expired) && spot::reads(v, &d)? {
            all.push(d);
        }
    }
    Ok(all)
}
operation!(Answers: NoInput => AnswersToYou, "decisions.answers", "Answers to you", "How the questions ended that you asked, as far as you have not said that you read it. Over MCP they come by themselves with whatever you do next, once.");
impl<O: Objects> Query for Answers<O> {
    fn run(v: &View, _: NoInput) -> Result<AnswersToYou, Fault> {
        let label = |d: &Decision| d.chosen.and_then(|c| d.options.get(c)).cloned();
        let mut items = Vec::new();
        for d in untold(v, &me(v)?)? {
            let before = match &d.instead_of {
                Some(old) if d.asked_by.member != v.actor().member => spot::decision(v, old)?.and_then(|o| label(&o)),
                _ => None,
            };
            let chosen = label(&d);
            items.push(AnswerToYou {
                answered_by: d.closed_by.as_ref().map(|c| author(v, &c.member)).transpose()?.map(|w| w.name),
                own_words: chosen.as_ref().is_some_and(|o| o.own_words),
                answer: chosen.map(|o| o.label),
                instead_of: before.map(|o| o.label),
                decision: d.id,
                question: d.question,
                why: d.comment,
                about: d.about,
            });
        }
        Ok(AnswersToYou { items })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeardAnswersIn {
    /// Those of `decisions.answers` that you read.
    pub decisions: Vec<String>,
}
operation!(HeardAnswers: HeardAnswersIn => AnswersToYou, "decisions.heard", "Say which answers you read", "Says that you read these answers of `decisions.answers`, so that whoever answered sees that you know. Over MCP this happens by itself.");
impl<O: Objects> Command for HeardAnswers<O> {
    fn run(tx: &mut Tx, i: HeardAnswersIn) -> Result<AnswersToYou, Fault> {
        let my = me(tx)?;
        let mine = untold(tx, &my)?;
        for mut d in mine.into_iter().filter(|d| i.decisions.contains(&d.id)) {
            d.heard_at = Some(tx.now());
            save(tx, &d)?;
            tx.emit(&d.place, &d.subject(), &DecisionHeard { decision: d.id.clone() })?;
        }
        <Answers<O> as Query>::run(tx, NoInput {})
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
/// What agents elsewhere asked about only this, which someone else has settled without an answer. Call as the system.
pub fn withdraw_about(tx: &mut Tx, about: &str, by: &str) -> Result<(), Fault> {
    for d in tx.by::<Decision>("state", &(false,), None, usize::MAX)?.items {
        let d = d.at(tx.now());
        let of = if d.about.is_empty() { d.conversation == about } else { d.about.iter().all(|a| a == about) };
        // A run that waits ends or goes on by itself, as does a question with a deadline, and whoever closes a ticket
        // knows of their own question.
        if d.state != Outcome::Open || !of || d.run.is_some() || d.deadline.is_some() || d.asked_by.member == by {
            continue;
        }
        if tx.get::<Member>(&d.asked_by.member)?.is_some_and(|m| m.is_agent()) {
            withdraw(tx, d, None)?;
        }
    }
    Ok(())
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
    /// Whether you can decide it differently, with `decisions.change`.
    #[serde(default)]
    pub can_change: bool,
    /// What agents handed in or finished with this answer, or with one that it replaced, as far as you may send it
    /// back. `decisions.change` does that with `send_back`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub built_on: Vec<BuiltOn>,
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
        can_change: can_change(v, &d)?,
        built_on: O::built_on(v, &d)?,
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
