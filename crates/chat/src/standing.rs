//! Standing answers: a person settles a kind of question in advance, within limits (NAV-14).
//!
//! What a question would lead to is never taken from its words. Whoever asks names the operation and
//! its input, and Plumbline tries it without keeping anything. What that touches is compared with the
//! limits, and the run that asked is held to them when it goes on. The rule is
//! `rules::decision::stands`.

use crate::model::*;
use crate::objects::Objects;
use crate::reading::{Writer, author, operation};
use crate::spot::me;
use crate::text::day;
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use rules::decision::{self as rule, Answerer, Standing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::marker::PhantomData;

/// After how many like answers one is offered.
const LIKE: usize = 3;
const DAY: u64 = 86_400_000;
/// How long the one that is offered lasts, and how long one can last.
const OFFERED: u64 = 30 * DAY;
const LONGEST: u64 = 366 * DAY;
/// How much one question can lead to, and how much one answer can cover.
const INPUTS: usize = 100;
const THINGS: u64 = 1000;

/// Which questions are answered without asking.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StandingAnswer {
    pub id: String,
    /// Goes up by one with each change.
    pub version: u64,
    /// The kind of action, such as `tickets.cancel`.
    pub operation: String,
    /// All that is touched has to be in one of these places.
    pub places: Vec<Scope>,
    /// The most things that one run may change or make under it.
    pub most: u64,
    /// Milliseconds since 1970.
    pub until: u64,
    /// The person whose answer it is. It ends when they could no longer give it themselves.
    pub set_by: String,
    pub set_at: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}
impl StandingAnswer {
    fn home(&self) -> Scope {
        self.places.first().cloned().unwrap_or_else(Scope::org)
    }
    fn rule(&self) -> String {
        format!("{KIND}:{}", self.id)
    }
}
impl Record for StandingAnswer {
    const TABLE: &'static str = "standing_answer";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.home()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        if self.removed { Vec::new() } else { vec![index("operation", (&self.operation, &self.id))] }
    }
}
/// How often one was used.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StandingUses {
    pub answer: String,
    pub place: Scope,
    pub times: u64,
    pub last: u64,
}
impl Record for StandingUses {
    const TABLE: &'static str = "standing_answer_uses";
    type Key = String;
    fn key(&self) -> String {
        self.answer.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}
/// What a run may still do with one operation, after a standing answer let it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeldTo {
    pub run: String,
    pub operation: String,
    pub place: Scope,
    pub places: BTreeSet<Scope>,
    pub most: u64,
    /// What its questions said it would touch, and what it did touch.
    pub said: BTreeSet<String>,
    pub did: BTreeSet<String>,
}
impl Record for HeldTo {
    const TABLE: &'static str = "standing_answer_held";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.operation.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

fn touched(v: &View, events: &[Event]) -> Result<Vec<Touch>, Fault> {
    let mut all = BTreeSet::new();
    for e in events {
        let is_new = v.version(&e.subject)? == 0;
        all.insert(Touch { about: e.subject.clone(), place: e.scope.clone(), is_new });
    }
    Ok(all.into_iter().collect())
}
/// Finds out what the options would do, as whoever asks.
pub(crate) fn would(tx: &mut Tx, who: &Actor, options: &[PollChoice]) -> Result<Vec<Would>, Fault> {
    let mut all = Vec::new();
    for (option, does) in options.iter().enumerate().filter_map(|(n, o)| Some((n, o.does.as_ref()?))) {
        if does.inputs.is_empty() || does.inputs.len() > INPUTS {
            return Err(Fault::invalid(format!("Say what the operation is given, 1 to {INPUTS} times.")));
        }
        let mut would = Would { option, operation: does.operation.clone(), touches: None, accepts: false };
        if tx.actor() == who {
            match tx.attempt(&does.operation, &does.inputs)? {
                Ok(done) => {
                    would.touches = Some(touched(tx, &done.events)?).filter(|t| !t.is_empty());
                    would.accepts = done.accepts;
                }
                Err(why) if why.code == RefusalCode::Invalid => {
                    return Err(Fault::invalid(format!(
                        "Option {option} could not be carried out as it is written: {}",
                        why.message
                    )));
                }
                // Asking for what one may not do is fine. A person looks at it then.
                Err(_) => {}
            }
        }
        all.push(would);
    }
    Ok(all)
}

/// A question, before it is asked.
pub(crate) struct Question<'a> {
    pub place: &'a Scope,
    pub ask: &'a [String],
    pub run: Option<&'a str>,
    pub options: &'a [PollChoice],
    pub would: &'a [Would],
    pub needs_person: bool,
    pub asked_again: bool,
}
fn may_set(v: &View, member: &str, places: &[Scope]) -> Result<bool, Fault> {
    let who = Actor::member(member, "system");
    if !v.get::<Member>(&who.member)?.is_some_and(|m| m.is_active_person()) {
        return Ok(false);
    }
    for p in places {
        if v.level_for(&who, p)? < Level::Write {
            return Ok(false);
        }
    }
    Ok(true)
}
/// Which option a standing answer takes, and which answer that is. If more than one option is covered,
/// nobody has said which, so a person does.
pub(crate) fn settles(tx: &mut Tx, q: &Question) -> Result<Option<(usize, Settled)>, Fault> {
    tx.as_system("whose answers apply is not for the asker to see, only that one did", |tx| {
        let mut found = None;
        for w in q.would {
            let Some(a) = covers(tx, q, w)? else { continue };
            if found.is_some() {
                return Ok(None);
            }
            found = Some((w.option, Settled { answer: a.id, version: a.version, set_by: a.set_by }));
        }
        Ok(found)
    })
}
fn covers(v: &View, q: &Question, w: &Would) -> Result<Option<StandingAnswer>, Fault> {
    let Some(touches) = &w.touches else { return Ok(None) };
    let held = match q.run {
        Some(run) => v.get::<HeldTo>(&(run.to_owned(), w.operation.clone()))?,
        None => None,
    };
    for a in v.by::<StandingAnswer>("operation", &(&w.operation,), None, usize::MAX)?.items {
        let mut things: BTreeSet<&String> = touches.iter().map(|t| &t.about).collect();
        things.extend(held.iter().flat_map(|h| &h.said));
        let setter = Actor::member(&a.set_by, "system");
        let who = Answerer {
            level: v.level_for(&setter, q.place)?,
            named: (!q.ask.is_empty()).then(|| q.ask.contains(&a.set_by)),
            in_person: true,
        };
        let s = Standing {
            same_kind: a.operation == w.operation,
            places: touches.iter().all(|t| a.places.contains(&t.place)),
            things: things.len() as u64,
            most: a.most,
            until: a.until,
            by_person: may_set(v, &a.set_by, &a.places)?,
            needs_person: q.needs_person,
            approves: q.options.get(w.option).is_none_or(|o| o.approves),
            accepts: w.accepts,
            asked_again: q.asked_again,
        };
        if rule::stands(rule::State::Open, None, v.now(), q.options.len(), w.option, who, s) {
            return Ok(Some(a));
        }
    }
    Ok(None)
}

/// Counts a use, and holds the run that asked to the limits.
pub(crate) fn used(tx: &mut Tx, d: &Decision, option: usize, by: &Settled) -> Result<(), Fault> {
    tx.as_system("the answer was just found to apply", |tx| {
        let Some(a) = tx.get::<StandingAnswer>(&by.answer)? else { return Ok(()) };
        let times = tx.get::<StandingUses>(&a.id)?.map_or(0, |u| u.times) + 1;
        tx.put(&StandingUses { answer: a.id.clone(), place: a.home(), times, last: tx.now() })?;
        let (Some(run), Some(w)) = (&d.run, d.would.iter().find(|w| w.option == option)) else { return Ok(()) };
        let held = tx.get::<HeldTo>(&(run.clone(), w.operation.clone()))?;
        let mut held = held.unwrap_or_else(|| HeldTo {
            run: run.clone(),
            operation: w.operation.clone(),
            place: d.place.clone(),
            places: BTreeSet::new(),
            most: 0,
            said: BTreeSet::new(),
            did: BTreeSet::new(),
        });
        held.most = held.most.max(a.most);
        held.places.extend(a.places);
        held.said.extend(w.touches.iter().flatten().map(|t| t.about.clone()));
        tx.put(&held)
    })
}
/// A person agreed to more than the standing answer that a run is held to.
pub(crate) fn allowed_by_hand(tx: &mut Tx, d: &Decision, option: usize) -> Result<(), Fault> {
    let (Some(run), Some(w)) = (&d.run, d.would.iter().find(|w| w.option == option)) else { return Ok(()) };
    tx.as_system("a person just decided it", |tx| {
        let Some(mut held) = tx.get::<HeldTo>(&(run.clone(), w.operation.clone()))? else { return Ok(()) };
        let touches: Vec<&Touch> = w.touches.iter().flatten().collect();
        held.most = held.most.saturating_add(touches.len() as u64);
        held.said.extend(touches.iter().map(|t| t.about.clone()));
        held.places.extend(touches.iter().map(|t| t.place.clone()));
        tx.put(&held)
    })
}
/// Stops a run that goes beyond what a standing answer let it do.
pub(crate) fn holds(tx: &mut Tx, operation: &str, did: &[Event]) -> Result<(), Fault> {
    let Some(run) = tx.actor().run.clone() else { return Ok(()) };
    let Some(mut held) = tx.get::<HeldTo>(&(run, operation.to_owned()))? else { return Ok(()) };
    held.did.extend(did.iter().map(|e| e.subject.clone()));
    let elsewhere = did.iter().any(|e| !held.places.contains(&e.scope));
    if elsewhere || held.did.len() as u64 > held.most {
        return Err(Fault::conflict(format!(
            "A standing answer let this run do this for at most {} things, in the places that it names. This goes beyond that. Ask again and say exactly what you would do, and a person decides.",
            held.most
        )));
    }
    tx.put(&held)
}

/// Ends the answers of people who could no longer give them.
pub(crate) fn on_access(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if !["access.given", "member.removed", "member.role_changed", "team.left"].contains(&e.kind.as_str()) {
        return Ok(());
    }
    for mut a in tx.by::<StandingAnswer>("operation", &(), None, usize::MAX)?.items {
        if !may_set(tx, &a.set_by, &a.places)? {
            (a.version, a.removed) = (a.version + 1, true);
            tx.put(&a)?;
            rulebook::ended(tx, &a.rule(), "Whoever set it could no longer answer such questions themselves.")?;
        }
    }
    Ok(())
}

/// A standing answer that someone could set, worked out from what they answered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StandingOffer")]
pub struct Offer {
    pub operation: String,
    pub places: Vec<Scope>,
    /// What those are called, in the same order.
    pub place_names: Vec<String>,
    /// The most that one of those questions was about.
    pub most: u64,
    pub until: u64,
    /// How many times in a row they said yes.
    pub times: usize,
}
/// What to offer whoever just answered a question like this for the third time.
pub(crate) fn offer<O: Objects>(v: &View, d: &Decision) -> Result<Option<Offer>, Fault> {
    let my = &v.actor().member;
    let mine = d.closed_by.as_ref().is_some_and(|c| c.member == *my) && d.settled.is_none() && d.chosen.is_some();
    if my.is_empty() || !mine || d.state != Outcome::Answered {
        return Ok(None);
    }
    let Some(w) = d.would.iter().find(|w| Some(w.option) == d.chosen) else { return Ok(None) };
    if !O::MAY_STAND.contains(&w.operation.as_str()) {
        return Ok(None);
    }
    let all = v.by::<Decision>("like", &(my, &w.operation), None, 20)?.items;
    let (mut times, mut most, mut places) = (0, 0, BTreeSet::new());
    for x in &all {
        let same = x.would.iter().find(|y| Some(y.option) == x.chosen && y.operation == w.operation);
        let plain = !x.needs_person && !x.asked_again && x.chosen.is_some_and(|c| !x.options[c].approves);
        let Some(touches) = same.filter(|y| plain && !y.accepts).and_then(|y| y.touches.as_ref()) else { break };
        times += 1;
        most = most.max(touches.len() as u64);
        places.extend(touches.iter().map(|t| t.place.clone()));
    }
    // Only beside the latest, so that it is not offered again in every old question.
    if times < LIKE || all.first().is_none_or(|x| x.id != d.id) {
        return Ok(None);
    }
    for p in &places {
        if v.level(p)? < Level::Manage {
            return Ok(None);
        }
    }
    let has = v.by::<StandingAnswer>("operation", &(&w.operation,), None, usize::MAX)?.items;
    if has.iter().any(|a| a.until > v.now() && places.iter().all(|p| a.places.contains(p))) {
        return Ok(None);
    }
    let places: Vec<Scope> = places.into_iter().collect();
    Ok(Some(Offer {
        operation: w.operation.clone(),
        place_names: names(v, &places)?,
        places,
        most,
        until: v.now() + OFFERED,
        times,
    }))
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetStandingIn {
    /// The one to change. A new one, if left out.
    #[serde(default)]
    pub id: Option<String>,
    /// The kind of action that is agreed to, such as `tickets.cancel`.
    pub operation: String,
    /// Where: the organization, teams or repositories, such as `team:core`. You have to manage them.
    pub places: Vec<Scope>,
    /// The most things that one run may change or make under it.
    pub most: u64,
    /// Until when, in milliseconds since 1970. At most a year from now.
    pub until: u64,
    /// Why, for whoever wonders later that nobody was asked.
    pub reason: String,
}
fn sensible<O: Objects>(v: &View, i: &SetStandingIn) -> Result<Option<StandingAnswer>, Fault> {
    if !O::MAY_STAND.contains(&i.operation.as_str()) {
        return Err(Fault::invalid(format!(
            "There can be no standing answer for {}. It is only for everyday work that can be put right afterwards, such as {}.",
            i.operation,
            O::MAY_STAND.first().copied().unwrap_or_default()
        )));
    }
    if i.places.is_empty() || i.places.len() > 20 {
        return Err(Fault::invalid("Name 1 to 20 places that it is for."));
    }
    for p in &i.places {
        let is_kind = *p == Scope::org() || p.0.starts_with("team:") || p.0.starts_with("repo:");
        if !is_kind || (*p != Scope::org() && v.get::<Place>(&p.0)?.is_none()) {
            return Err(Fault::not_found("such organization, team or repository"));
        }
    }
    if i.most == 0 || i.most > THINGS {
        return Err(Fault::invalid(format!("It can cover 1 to {THINGS} things.")));
    }
    if i.until <= v.now() || i.until > v.now().saturating_add(LONGEST) {
        return Err(Fault::invalid("It has to end in the future, and within a year. You can set it again then."));
    }
    i.id.as_ref().map(|id| standing(v, id)).transpose()
}
fn standing(v: &View, id: &str) -> Result<StandingAnswer, Fault> {
    let a = v.get::<StandingAnswer>(&id.to_owned())?.filter(|a| !a.removed);
    a.ok_or_else(|| Fault::not_found("such standing answer"))
}

operation!(Set: SetStandingIn => StandingAnswer, "decisions.set_standing", "Set a standing answer", "Says yes in advance to a kind of question, within limits: which action, where, how much, and until when. Questions that would do exactly that are then settled without asking anyone, each one is recorded, and the run that asked is held to the limits.", NEEDS_PERSON);
impl<O: Objects> Command for Set<O> {
    fn run(tx: &mut Tx, i: SetStandingIn) -> Result<StandingAnswer, Fault> {
        let my = me(tx)?;
        let old = sensible::<O>(tx, &i)?;
        for p in i.places.iter().chain(old.iter().flat_map(|o| &o.places)) {
            tx.allow(Action::ChangeRules, p)?;
        }
        if old.as_ref().is_some_and(|o| i.places.first() != Some(&o.home())) {
            return Err(Fault::invalid("Keep the first place as it is, or set another standing answer."));
        }
        if !may_set(tx, &my, &i.places)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person can set a standing answer, and only for questions that they could answer themselves.",
            ));
        }
        let mut places = i.places;
        let mut seen = BTreeSet::new();
        places.retain(|p| seen.insert(p.clone()));
        let a = StandingAnswer {
            version: old.as_ref().map_or(1, |o| o.version + 1),
            id: old.map_or_else(|| tx.new_id(), |o| o.id),
            operation: i.operation,
            places,
            most: i.most,
            until: i.until,
            set_by: my,
            set_at: tx.now(),
            removed: false,
        };
        tx.put(&a)?;
        tell(tx, &a, &i.reason)?;
        Ok(a)
    }
}
fn tell(tx: &mut Tx, a: &StandingAnswer, reason: &str) -> Result<(), Fault> {
    let s = rulebook::Saving { id: a.rule(), place: a.home(), version: a.version, reason, removed: a.removed };
    rulebook::saved(tx, s)
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct EndStandingIn {
    pub id: String,
    pub reason: String,
}
pub struct End;
impl Operation for End {
    const NAME: &'static str = "decisions.end_standing";
    const TITLE: &'static str = "End a standing answer";
    const ABOUT: &'static str =
        "Asks people again from now on. What was settled before stays, and anyone can ask a settled question again.";
    type In = EndStandingIn;
    type Out = StandingAnswer;
}
impl Command for End {
    fn run(tx: &mut Tx, i: EndStandingIn) -> Result<StandingAnswer, Fault> {
        let mut a = standing(tx, &i.id)?;
        tx.allow(Action::ChangeRules, &a.home())?;
        (a.version, a.removed) = (a.version + 1, true);
        tx.put(&a)?;
        tell(tx, &a, &i.reason)?;
        Ok(a)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StandingOut {
    #[serde(flatten)]
    pub answer: StandingAnswer,
    pub set_by_member: Writer,
    /// What the places are called, in the same order.
    pub place_names: Vec<String>,
    /// Why it was set, in their words.
    pub reason: Option<String>,
    /// Its time is over, so it settles nothing any more.
    pub over: bool,
    /// How many questions it settled, and when the last one.
    pub times: u64,
    pub last: Option<u64>,
    pub can_change: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AllStanding {}
operation!(List: AllStanding => Vec<StandingOut>, "decisions.standing", "Standing answers", "The questions that people have settled in advance, where you can see them: which action, where, how much, until when, whose answer it is and how often it was used. To see the questions that one settled, use decisions.list.");
impl<O: Objects> Query for List<O> {
    fn run(v: &View, _: AllStanding) -> Result<Vec<StandingOut>, Fault> {
        let mut all = Vec::new();
        for a in v.by::<StandingAnswer>("operation", &(), None, usize::MAX)?.items {
            let uses = v.get::<StandingUses>(&a.id)?;
            all.push(StandingOut {
                set_by_member: author(v, &a.set_by)?,
                place_names: names(v, &a.places)?,
                reason: v.get::<rulebook::Rule>(&a.rule())?.and_then(|r| r.last()?.reason.clone()),
                over: a.until <= v.now(),
                times: uses.as_ref().map_or(0, |u| u.times),
                last: uses.map(|u| u.last),
                can_change: v.level(&a.home())? >= Level::Manage,
                answer: a,
            });
        }
        Ok(all)
    }
}

const KIND: &str = "standing_answer";
/// As a kind of rule in the rulebook (FAC-28).
pub const fn rules<O: Objects>() -> rulebook::Kind {
    rulebook::Kind {
        name: KIND,
        ops: &["decisions.set_standing", "decisions.end_standing"],
        about: about::<O>,
        set: set::<O>,
        now,
    }
}
fn read<T: serde::de::DeserializeOwned>(input: &Value) -> Result<T, Fault> {
    serde_json::from_value(input.clone()).map_err(|e| Fault::invalid(format!("This is not a standing answer: {e}.")))
}
fn about<O: Objects>(v: &View, op: &str, input: &Value) -> Result<rulebook::About, Fault> {
    if op == End::NAME {
        let i: EndStandingIn = read(input)?;
        let a = standing(v, &i.id)?;
        let reads = rulebook::Reads { says: vec!["This rule ends.".into()], ..reads(v, &a)? };
        return Ok(rulebook::About { place: a.home(), rule: Some(a.rule()), reads });
    }
    let i: SetStandingIn = read(input)?;
    let old = sensible::<O>(v, &i)?;
    let new = StandingAnswer {
        id: String::new(),
        version: 0,
        operation: i.operation,
        places: i.places,
        most: i.most,
        until: i.until,
        set_by: String::new(),
        set_at: 0,
        removed: false,
    };
    Ok(rulebook::About { place: new.home(), rule: old.map(|o| o.rule()), reads: reads(v, &new)? })
}
fn set<O: Objects>(tx: &mut Tx, op: &str, input: Value) -> Result<String, Fault> {
    if op == End::NAME { Ok(End::run(tx, read(&input)?)?.rule()) } else { Ok(Set::<O>::run(tx, read(&input)?)?.rule()) }
}
fn now(v: &View, r: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    let id = r.id.split_once(':').map_or("", |(_, id)| id).to_owned();
    v.get::<StandingAnswer>(&id)?.map_or_else(|| Ok(rulebook::Reads::default()), |a| reads(v, &a))
}
/// What places are called, for someone who may not see them all.
fn names(v: &View, places: &[Scope]) -> Result<Vec<String>, Fault> {
    let name = |p: &Scope| {
        if *p == Scope::org() {
            return Ok("the organization itself".to_owned());
        }
        Ok(v.get::<Place>(&p.0)?.map_or_else(|| "a place that you cannot see".to_owned(), |p| p.name))
    };
    places.iter().map(name).collect()
}
fn reads(v: &View, a: &StandingAnswer) -> Result<rulebook::Reads, Fault> {
    let title = v.registry().ops.get(a.operation.as_str()).map_or(a.operation.as_str(), |o| o.title);
    Ok(rulebook::Reads {
        title: format!("Standing answer: {title}"),
        says: vec![
            "Questions whether to do this are answered with yes, and nobody is asked.".into(),
            format!("Only in {}.", names(v, &a.places)?.join(", ")),
            if a.most == 1 {
                "At most 1 thing for each run.".into()
            } else {
                format!("At most {} things for each run.", a.most)
            },
            format!("Until {}.", day(a.until)),
        ],
        address: "/chat/decisions?view=standing".into(),
    })
}
