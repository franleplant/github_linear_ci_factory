//! Who has a question now (NAV-14): someone takes it, hands it on, or lets another person answer
//! theirs for a while, and one that a team was asked moves on when nobody takes it. The rules are
//! `rules::decision::may_pass` and `moves_on`. An agent never gets a question this way.

use crate::decisions::{WhichDecision, answerer, decision, over};
use crate::model::*;
use crate::reading::{Writer, author};
use crate::spot::{me, save};
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use rules::decision::{self as rule, Answerer};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Rings when a question that names nobody has waited long enough.
pub const MOVE_ON: &str = "decisions.move_on";
/// How long it waits for each person.
pub const WAIT: u64 = 4 * 60 * 60_000;
const YEAR: u64 = 366 * 24 * 60 * 60_000;

/// Someone answers what another person is asked, and decides what their agents need, until a time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StandIn {
    pub member: String,
    pub to: String,
    pub until: u64,
    /// Also what their agents need. Not where it was chosen before that was a part of it.
    #[serde(default)]
    pub agents: bool,
}
impl Record for StandIn {
    const TABLE: &'static str = "stand_in";
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("to", (&self.to, &self.member))]
    }
}

/// Whether someone is a person who could answer this, had it named nobody.
fn could_answer(v: &View, d: &Decision, id: &str) -> Result<bool, Fault> {
    let person = v.as_system("whether they are a person", |v| v.get::<Member>(&id.to_owned()))?;
    Ok(person.is_some_and(|m| m.is_active_person())
        && v.level_for(&Actor::member(id, "system"), &d.place)? >= Level::Write)
}
/// Who answers this for someone at the moment, if they chose anyone who may.
fn stand_in(v: &View, d: &Decision, member: &str) -> Result<Option<String>, Fault> {
    let chosen = v.as_system("whoever stands in may answer", |v| v.get::<StandIn>(&member.to_owned()))?;
    let Some(s) = chosen.filter(|s| s.until > v.now()) else { return Ok(None) };
    Ok(could_answer(v, d, &s.to)?.then_some(s.to))
}
/// Who decides at the moment what someone's agents need, if they chose anyone.
pub fn for_agents(v: &View, member: &str) -> Result<Option<String>, Fault> {
    let chosen = v.as_system("whoever stands in may decide", |v| v.get::<StandIn>(&member.to_owned()))?;
    let Some(s) = chosen.filter(|s| s.agents && s.until > v.now()) else { return Ok(None) };
    let here = v.as_system("whether they are a person", |v| v.get::<Member>(&s.to))?;
    Ok(here.is_some_and(|m| m.is_active_person()).then_some(s.to))
}
/// The people for whom someone decides at the moment what their agents need.
pub fn agents_of(v: &View, who: &str) -> Result<Vec<String>, Fault> {
    let all = v.as_system("those they decide for", |v| v.by::<StandIn>("to", &(who,), None, usize::MAX))?.items;
    Ok(all.into_iter().filter(|s| s.agents && s.until > v.now()).map(|s| s.member).collect())
}
/// Whom to tell of a question that was asked of someone: them, or who stands in for them.
pub fn who_has(v: &View, d: &Decision, asked: &str) -> Result<String, Fault> {
    Ok(stand_in(v, d, asked)?.unwrap_or_else(|| asked.to_owned()))
}
/// Whether they answer it for anyone who was asked by name.
pub(crate) fn stands_in_for(v: &View, d: &Decision, who: &str) -> Result<bool, Fault> {
    for m in &d.ask {
        if stand_in(v, d, m)?.is_some_and(|to| to == who) {
            return Ok(true);
        }
    }
    Ok(false)
}
/// Whom an open question waits for.
pub fn waits_for(v: &View, d: &Decision) -> Result<Vec<String>, Fault> {
    if d.clone().at(v.now()).state != Outcome::Open {
        return Ok(vec![]);
    }
    if let Some(m) = &d.taken {
        return Ok(vec![m.clone()]);
    }
    let mut all: Vec<String> = Vec::new();
    for m in d.ask.iter().chain(&d.told) {
        let who = who_has(v, d, m)?;
        if !all.contains(&who) {
            all.push(who);
        }
    }
    Ok(all)
}
/// The open questions that wait for someone, also those of the people they stand in for.
pub fn waiting(v: &View, who: &str, most: usize) -> Result<Vec<Decision>, Fault> {
    let others = v.as_system("those they answer for", |v| v.by::<StandIn>("to", &(who,), None, usize::MAX))?.items;
    let mut all: Vec<Decision> = Vec::new();
    for m in std::iter::once(who.to_owned()).chain(others.into_iter().map(|s| s.member)) {
        for d in v.by::<Decision>("asked", &(&m,), None, most)?.items {
            if all.iter().all(|a| a.id != d.id) && waits_for(v, &d)?.iter().any(|w| w == who) {
                all.push(d);
            }
        }
    }
    Ok(all)
}

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            type In = $in;
            type Out = $out;
        }
    };
}

/// An open one that whoever asks may answer, and is a person.
fn theirs(tx: &Tx, id: &str) -> Result<(String, Decision), Fault> {
    let my = me(tx)?;
    let d = decision(tx, id)?;
    if rule::at(d.rule(), d.deadline, tx.now()) != rule::State::Open {
        return Err(over(tx, &d)?);
    }
    if !tx.get::<Member>(&my)?.is_some_and(|m| m.is_active_person()) {
        return Err(Fault::refuse(RefusalCode::Forbidden, "Only a person can take a question or hand it on."));
    }
    if !crate::decisions::may_answer(tx, &d)? {
        return Err(Fault::refuse(
            RefusalCode::Forbidden,
            "Only someone who may answer this can take it or hand it on.",
        ));
    }
    Ok((my, d))
}

operation!(Take: WhichDecision => Decision, "decisions.take", "Take", "Says that you will answer an open decision, so that the others who were asked need not. They see that you have it, and it waits only for you.");
impl Command for Take {
    fn run(tx: &mut Tx, i: WhichDecision) -> Result<Decision, Fault> {
        let (my, mut d) = theirs(tx, &i.decision)?;
        match &d.taken {
            Some(m) if *m == my => return Ok(d),
            Some(m) => {
                return Err(Fault::conflict(format!(
                    "{} took this already. If you know the answer, you can still give it.",
                    author(tx, m)?.name
                )));
            }
            None => d.taken = Some(my.clone()),
        }
        save(tx, &d)?;
        tx.emit(&d.place, &d.subject(), &DecisionTaken { decision: d.id.clone(), by: Some(my) })?;
        Ok(d)
    }
}

operation!(GiveBack: WhichDecision => Decision, "decisions.give_back", "Give back", "Gives back a decision that you took, so that it waits for everyone who was asked again.");
impl Command for GiveBack {
    fn run(tx: &mut Tx, i: WhichDecision) -> Result<Decision, Fault> {
        let (my, mut d) = theirs(tx, &i.decision)?;
        if d.taken.as_ref() != Some(&my) {
            return Err(Fault::conflict("You have not taken this, so there is nothing to give back."));
        }
        d.taken = None;
        save(tx, &d)?;
        if d.ask.is_empty() || !d.or_else.is_empty() {
            tx.at(MOVE_ON, &d.place, json!({ "decision": d.id }), tx.now().saturating_add(WAIT))?;
        }
        tx.emit(&d.place, &d.subject(), &DecisionTaken { decision: d.id.clone(), by: None })?;
        Ok(d)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HandOverIn {
    pub decision: String,
    /// The person who should answer instead of you.
    pub to: String,
    /// Why them, or what they should know.
    #[serde(default)]
    pub why: String,
}
operation!(HandOver: HandOverIn => Decision, "decisions.hand_over", "Hand over", "Hands an open decision that waits for you to another person, who has to be able to write where it was asked. Whoever asked sees who has it now.");
impl Command for HandOver {
    fn run(tx: &mut Tx, i: HandOverIn) -> Result<Decision, Fault> {
        let (my, mut d) = theirs(tx, &i.decision)?;
        let why = i.why.trim().to_owned();
        if why.chars().count() > 500 {
            return Err(Fault::invalid("Say why in at most 500 characters."));
        }
        let to = someone_else(tx, &my, &i.to)?;
        let other = Answerer {
            level: tx.level_for(&Actor::member(&to.id, "system"), &d.place)?,
            named: None,
            in_person: false,
        };
        if !rule::may_pass(answerer(tx, &d)?, other, to.is_active_person()) {
            return Err(Fault::invalid(format!(
                "{} could not answer this, because they cannot write where it was asked. Choose someone who can.",
                to.name
            )));
        }
        // What came to them for someone else goes on for that person too.
        let mut gone = vec![my.clone()];
        for m in &d.ask {
            if stand_in(tx, &d, m)?.as_ref() == Some(&my) {
                gone.push(m.clone());
            }
        }
        let list = if d.ask.is_empty() { &mut d.told } else { &mut d.ask };
        list.retain(|m| !gone.contains(m) && *m != to.id);
        list.push(to.id.clone());
        d.told.retain(|m| *m != my);
        hand(tx, &mut d, Some(my), to.id, why)?;
        Ok(d)
    }
}
fn hand(tx: &mut Tx, d: &mut Decision, from: Option<String>, to: String, why: String) -> Result<(), Fault> {
    d.taken = None;
    d.handed.push(Handed { from: from.clone(), to: to.clone(), why, gone: false, at: tx.now() });
    save(tx, d)?;
    tx.emit(&d.place, &d.subject(), &DecisionHanded { decision: d.id.clone(), from, to })
}
fn someone_else(v: &View, my: &str, to: &str) -> Result<Member, Fault> {
    if to == my {
        return Err(Fault::invalid("That is you. Choose someone else."));
    }
    let to = v.get::<Member>(&to.to_owned())?.ok_or_else(|| Fault::not_found("such member"))?;
    if !to.is_active_person() {
        return Err(Fault::invalid("Only a person who is still here can answer for you. Choose one."));
    }
    Ok(to)
}

/// Nobody took what a team was asked. It goes to one more person who may answer it, the one with
/// the fewest questions first, until everyone had it.
pub fn on_move(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["decision"].as_str().unwrap_or_default().to_owned();
    let Some(mut d) = tx.get::<Decision>(&id)? else { return Ok(()) };
    let since = d.handed.last().map_or(d.asked_at, |h| h.at);
    let is_open = rule::at(d.rule(), d.deadline, tx.now()) == rule::State::Open;
    // Whoever gives it back sets another time.
    let named = !d.ask.is_empty();
    if !is_open || d.taken.is_some() || (named && d.or_else.is_empty()) {
        return Ok(());
    }
    let again = json!({ "decision": d.id });
    if !rule::moves_on(d.rule(), d.deadline, tx.now(), since, WAIT, false) {
        return tx.at(MOVE_ON, &d.place, again, since.saturating_add(WAIT)).map(drop);
    }
    if named {
        // Those who were asked first can still answer.
        let mut next = Vec::new();
        for to in std::mem::take(&mut d.or_else) {
            if could_answer(tx, &d, &to)? {
                next.push(to);
            }
        }
        if next.is_empty() {
            // They left, or may no longer answer.
            next = instead_of(tx, &d)?;
        }
        for to in next {
            if !d.ask.contains(&to) {
                d.ask.push(to.clone());
                hand(tx, &mut d, None, to, String::new())?;
            }
        }
        return save(tx, &d);
    }
    let had = |m: &str| {
        d.asked_by.member == m
            || d.told.iter().any(|t| t == m)
            || d.handed.iter().any(|h| h.to == m || h.from.as_deref() == Some(m))
    };
    // Those who are known to come next go before the rest.
    let mut next: Option<(bool, usize, String)> = None;
    for m in tx.list::<Member>(&(), None, usize::MAX)?.items {
        if had(&m.id) || !could_answer(tx, &d, &m.id)? {
            continue;
        }
        let has = tx.by::<Decision>("asked", &(&m.id,), None, 100)?.items.len();
        let later = !d.or_else.contains(&m.id);
        if next.as_ref().is_none_or(|(l, least, id)| (later, has, &m.id) < (*l, *least, id)) {
            next = Some((later, has, m.id));
        }
    }
    let Some((.., to)) = next else { return Ok(()) };
    d.told = vec![to.clone()];
    hand(tx, &mut d, None, to, String::new())?;
    tx.at(MOVE_ON, &d.place, again, tx.now().saturating_add(WAIT)).map(drop)
}

/// Someone who is no longer here answers nothing. What only they were asked goes to whoever answers for the agent that
/// asked, or else to someone who manages the place, and whoever asked goes on waiting for the same question. An agent
/// that nobody answers for keeps its question until somebody does.
pub(crate) fn on_leaving(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let open = match e.kind.as_str() {
        "member.removed" => {
            let m = e.data["member"].as_str().unwrap_or_default();
            tx.by::<Decision>("asked", &(m,), None, usize::MAX)?.items
        }
        "agent.sponsor_changed" => crate::decisions::asked_by(tx, e.data["agent"].as_str().unwrap_or_default())?,
        _ => return Ok(()),
    };
    for d in open {
        if d.clone().at(tx.now()).state == Outcome::Open {
            goes_on(tx, d)?;
        }
    }
    Ok(())
}
fn goes_on(tx: &mut Tx, mut d: Decision) -> Result<(), Fault> {
    let gone = |tx: &Tx, m: &String| Ok::<_, Fault>(!tx.get::<Member>(m)?.is_some_and(|m| m.active));
    let mut left = None;
    if let Some(m) = d.taken.clone()
        && gone(tx, &m)?
    {
        (d.taken, left) = (None, Some(m));
    }
    let was_taken = left.is_some();
    let named = !d.ask.is_empty();
    let mut here = Vec::new();
    for m in if named { d.ask.clone() } else { d.told.clone() } {
        if gone(tx, &m)? {
            left.get_or_insert(m);
        } else {
            here.push(m);
        }
    }
    // Everyone who has it is here.
    let Some(left) = left else { return Ok(()) };
    if d.taken.is_some() {
        return Ok(());
    }
    if !named {
        // Anyone who can write there may answer, so it moves on to the next of them.
        d.told = here;
        save(tx, &d)?;
        return tx.at(MOVE_ON, &d.place, json!({ "decision": d.id }), tx.now().saturating_add(WAIT)).map(drop);
    }
    if !here.is_empty() && !was_taken {
        // The others were asked already.
        d.ask = here;
        return save(tx, &d);
    }
    let to = if here.is_empty() { instead_of(tx, &d)? } else { here };
    if to.is_empty() {
        return Ok(());
    }
    d.ask = to.clone();
    for m in to {
        d.handed.push(Handed { from: Some(left.clone()), to: m.clone(), why: String::new(), gone: true, at: tx.now() });
        save(tx, &d)?;
        tx.emit(&d.place, &d.subject(), &DecisionHanded { decision: d.id.clone(), from: Some(left.clone()), to: m })?;
    }
    Ok(())
}
/// Who answers a question of an agent that nobody is there for: whoever answers for it, or someone who manages the
/// place, the one with the fewest questions first.
fn instead_of(tx: &Tx, d: &Decision) -> Result<Vec<String>, Fault> {
    let asker = tx.get::<Member>(&d.asked_by.member)?;
    let mut all = Vec::new();
    if let Some(a) = asker.filter(Member::is_agent) {
        let sponsors: Vec<String> = match a.sponsor {
            Some(Subject::Member(m)) => vec![m],
            Some(Subject::Team(t)) => tx.everyone_in(&t)?.into_iter().collect(),
            None => vec![],
        };
        let mut nobody = true;
        for m in sponsors {
            if tx.get::<Member>(&m)?.is_some_and(|m| m.is_active_person()) {
                nobody = false;
                if could_answer(tx, d, &m)? {
                    all.push(m);
                }
            }
        }
        if nobody || !all.is_empty() {
            return Ok(all);
        }
    }
    let mut next: Option<(usize, String)> = None;
    for m in tx.list::<Member>(&(), None, usize::MAX)?.items {
        let manages = m.is_active_person() && tx.level_for(&Actor::member(&m.id, "system"), &d.place)? >= Level::Manage;
        if !manages || m.id == d.asked_by.member {
            continue;
        }
        let has = tx.by::<Decision>("asked", &(&m.id,), None, 100)?.items.len();
        if next.as_ref().is_none_or(|(least, id)| (has, &m.id) < (*least, id)) {
            next = Some((has, m.id));
        }
    }
    Ok(next.into_iter().map(|(_, id)| id).collect())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StandInIn {
    /// The person who answers for you. Left out, you answer yourself again.
    #[serde(default)]
    pub to: Option<String>,
    /// Until when, in milliseconds since 1970.
    #[serde(default)]
    pub until: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StandInOut {
    /// Whose questions they are, and who answers them.
    pub member: Writer,
    pub to: Writer,
    /// Milliseconds since 1970.
    pub until: u64,
    /// Whether they also decide what that person's agents need.
    #[serde(default)]
    pub agents: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StandIns {
    /// Who answers for you.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yours: Option<StandInOut>,
    /// For whom you answer.
    pub others: Vec<StandInOut>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Nothing {}
fn stand_ins(v: &View, my: &str) -> Result<StandIns, Fault> {
    let shown = |s: StandIn| {
        let (member, to) = (author(v, &s.member)?, author(v, &s.to)?);
        Ok::<_, Fault>(StandInOut { member, to, until: s.until, agents: s.agents })
    };
    let now = |s: &StandIn| s.until > v.now();
    let others = v.as_system("those they answer for", |v| v.by::<StandIn>("to", &(my,), None, usize::MAX))?.items;
    Ok(StandIns {
        yours: v.get::<StandIn>(&my.to_owned())?.filter(now).map(shown).transpose()?,
        others: others.into_iter().filter(now).map(shown).collect::<Result<_, _>>()?,
    })
}
operation!(ShowStandIns: Nothing => StandIns, "decisions.stand_ins", "Who answers for whom", "Who answers your questions for a while, and for whom you do.");
impl Query for ShowStandIns {
    fn run(v: &View, _: Nothing) -> Result<StandIns, Fault> {
        stand_ins(v, &me(v)?)
    }
}
operation!(SetStandIn: StandInIn => StandIns, "decisions.stand_in", "Let someone answer for you", "Hands all questions that wait for you, and what your agents ask for, to another person until a time you choose, such as while you are on leave. They can give your agents access that they could give themselves, let them spend more on a task, tell them what to do and end tasks. What is about a place where they cannot write still waits for you, and you can always answer yourself.");
impl Command for SetStandIn {
    fn run(tx: &mut Tx, i: StandInIn) -> Result<StandIns, Fault> {
        let my = me(tx)?;
        if !tx.get::<Member>(&my)?.is_some_and(|m| m.is_active_person()) {
            return Err(Fault::refuse(RefusalCode::Forbidden, "Only a person can choose who answers for them."));
        }
        let old = tx.get::<StandIn>(&my)?;
        match (&i.to, i.until) {
            (None, _) => old.iter().try_for_each(|s| tx.remove(s))?,
            (Some(_), None) => return Err(Fault::invalid("Say until when they answer for you.")),
            (Some(to), Some(until)) => {
                if until <= tx.now() || until - tx.now() > YEAR {
                    return Err(Fault::invalid("Choose a time in the coming year."));
                }
                let to = someone_else(tx, &my, to)?;
                let theirs = tx.as_system("whether they are away too", |tx| tx.get::<StandIn>(&to.id))?;
                if theirs.is_some_and(|s| s.until > tx.now()) {
                    return Err(Fault::conflict(format!(
                        "{} lets someone else answer at the moment. Choose another person.",
                        to.name
                    )));
                }
                tx.put(&StandIn { member: my.clone(), to: to.id, until, agents: true })?;
            }
        }
        tx.emit(&Scope::member(&my), &format!("member:{my}"), &StandInChanged { member: my.clone(), to: i.to })?;
        stand_ins(tx, &my)
    }
}
