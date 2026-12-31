//! Steering much work of agents at once (FAC-34): pausing, stopping, or reprioritizing all of it for
//! a goal, a project, a team, a repository or one agent, in one action.
//!
//! What one covers is worked out each time from what the work is about, so that work which starts
//! later is covered too. Someone's action takes effect where they manage the place that the work
//! belongs to. For the other places it is a proposal, which someone who manages them accepts or not.
//! Whoever may pause an agent itself (LIFE-8) decides over all of its work, in every place.
//! `crates/app` knows the areas that agents work in ([`Steered`]).

use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use rules::steering as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The timer that ends a pause at the time that was set.
pub const OVER: &str = "fleet.pause_over";
/// How many that are over are listed.
const PAST: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SteerKind {
    /// Work stops where it can be taken up again, and no new work starts, until someone resumes it.
    Pause,
    /// Tasks end, with cleanup, and agents give their tickets back. New work can start.
    Stop,
    /// Every open ticket that no person has gets this priority.
    Priority,
}
/// Whether someone who manages a place agreed to what another person wants there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SteerPlace")]
pub struct Place {
    pub place: Scope,
    /// It takes effect here. Absent while nobody has answered.
    pub agreed: Option<bool>,
    /// Whoever answered. Absent where whoever steered manages the place themselves.
    pub by: Option<Author>,
    pub at: Option<u64>,
}
/// An agent that was told of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SteerTold")]
pub struct Told {
    pub ticket: String,
    pub member: String,
    pub place: Scope,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Steering {
    pub id: String,
    /// `initiative:ID`, `project:ID`, `team:ID`, `repo:ID` or `agent:ID`.
    pub of: String,
    pub kind: SteerKind,
    /// 0 is urgent, 4 is lowest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    pub why: String,
    pub by: Author,
    pub at: u64,
    /// When a pause ends by itself.
    pub until: Option<u64>,
    pub ended_at: Option<u64>,
    /// Who resumed it. Absent if its time came.
    pub ended_by: Option<Author>,
    pub places: Vec<Place>,
    /// Agents that held a ticket it covers.
    pub told: Vec<Told>,
    /// Everything it changed, so that ending it touches only that.
    pub did: BTreeSet<String>,
    /// Those of them that whoever steered could steer without managing the place, because they
    /// started it or answer for the agent (FAC-7). What a place answers does not count for these.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub own: BTreeSet<String>,
    /// It pauses an agent itself, which can then do nothing at all here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub itself: bool,
    /// Where `of` belongs, and so who can read this.
    pub place: Scope,
    pub origin: Origin,
}
impl Record for Steering {
    const TABLE: &'static str = "steering";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("newest", (u64::MAX - self.at, &self.id))];
        if self.kind == SteerKind::Pause && self.ended_at.is_none() {
            all.push(index("holds", (&self.id,)));
        }
        if self.is_open() {
            all.push(index("open", (&self.id,)));
        }
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
impl Steering {
    pub fn subject(&self) -> String {
        format!("steering:{}", self.id)
    }
    pub fn holds(&self, now: u64) -> bool {
        self.kind == SteerKind::Pause && rule::holds(self.ended_at.is_some(), self.until, now)
    }
    /// Someone can still agree to it, or it is a pause that has not ended.
    fn is_open(&self) -> bool {
        self.ended_at.is_none() && (self.kind == SteerKind::Pause || self.places.iter().any(|p| p.agreed.is_none()))
    }
    fn agreed(&self, place: &Scope) -> Option<bool> {
        self.places.iter().find(|p| p.place == *place).and_then(|p| p.agreed)
    }
    /// What a place needs of whoever decides over it.
    fn level(kind: SteerKind) -> Level {
        if kind == SteerKind::Priority { Level::Write } else { Level::Manage }
    }
}

macro_rules! event {
    ($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* }) => {
        #[derive(Serialize, JsonSchema)]
        pub struct $name { $(pub $f: $t),* }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
        }
    };
}
event!(Begun "steering.begun" "All agent work for a goal, project, team, repository or agent was paused, stopped, or given another priority." { steering: String, kind: SteerKind });
event!(Asked "steering.asked" "Someone wants to steer agent work in a place that they do not manage. Someone who does can agree." { steering: String, place: Scope });
event!(Answered "steering.answered" "Whoever manages a place agreed to steering the agent work there, or not." { steering: String, place: Scope, agreed: bool, to: String });
event!(Ended "steering.ended" "Work of agents that was paused together goes on." { steering: String });
event!(ToldOf "steering.told" "An agent holds a ticket that this covers, and should write a note on where it stands." { steering: String, ticket: String, member: String, kind: SteerKind, over: bool });

/// Work of an agent, or that one could take.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SteerWork")]
pub struct Work {
    /// `ticket:ID` or `run:ID`.
    pub about: String,
    pub title: String,
    pub place: Scope,
    /// The agent that is on it. Absent for a workflow that no agent owns, and for a ticket that nobody has.
    pub member: Option<String>,
    /// It goes on now. Otherwise it only waits for an agent to take it.
    pub now: bool,
}
type Covers = fn(&View, of: &str, place: &Scope, about: &str, who: Option<&str>) -> Result<bool, Fault>;
/// The areas that agents work in. `crates/app` fills it in.
pub struct Steered {
    /// Where a goal, project, team, repository or agent belongs, if it can be steered and is there.
    pub target: fn(&View, &str) -> Result<Option<Scope>, Fault>,
    /// The places in which work for it can begin.
    pub places: fn(&View, &str) -> Result<BTreeSet<Scope>, Fault>,
    /// All open work for it that no person has.
    pub work: fn(&View, &str) -> Result<Vec<Work>, Fault>,
    /// Whether whoever asks may steer a piece of work without managing its place (FAC-7).
    pub own: fn(&View, &Work) -> Result<bool, Fault>,
    /// Whether whoever asks may pause and stop all of it, whatever places it is in, because it is an
    /// agent that they decide over (LIFE-8).
    pub itself: fn(&View, &str) -> Result<bool, Fault>,
    /// Pauses an agent itself, or ends that.
    pub hold: fn(&mut Tx, &Steering, bool) -> Result<(), Fault>,
    /// Whether something in a place, about something, is work for it. `who` is the agent that does it.
    pub covers: Covers,
    /// Does it to one piece of work, and says whether that changed anything.
    pub steer: fn(&mut Tx, &Steering, &Work) -> Result<bool, Fault>,
    /// Which pause holds a piece of work now, and what that is about.
    pub held: fn(&View, &str) -> Result<Option<Held>, Fault>,
    /// Lets it go on, or leaves it to another pause.
    pub release: fn(&mut Tx, &str, Option<&Steering>) -> Result<(), Fault>,
    /// Whether an agent wrote on a ticket where it stands after a time, or has it no more.
    pub answered: fn(&View, &Told, u64) -> Result<bool, Fault>,
}
pub struct Held {
    pub by: Option<String>,
    pub place: Scope,
    pub about: String,
    pub member: Option<String>,
}

/// The pause that covers work in a place about something, if there is one now.
pub fn paused_by(v: &View, place: &Scope, about: &str, who: Option<&str>) -> Result<Option<Steering>, Fault> {
    let Ok(covers) = v.service::<Steered>().map(|s| s.covers) else { return Ok(None) };
    v.as_system("a pause counts for all work, whoever can see it", |v| {
        for s in v.by::<Steering>("holds", &(), None, usize::MAX)?.items {
            if s.holds(v.now()) && is_for(v, &s, place)? && covers(v, &s.of, place, about, who)? {
                return Ok(Some(s));
            }
        }
        Ok(None)
    })
}
/// Whether one takes effect in a place. A place that came later counts if whoever steered manages it.
fn is_for(v: &View, s: &Steering, place: &Scope) -> Result<bool, Fault> {
    match s.places.iter().find(|p| p.place == *place) {
        Some(p) => Ok(p.agreed == Some(true)),
        None => Ok(v.level_for(&Actor::member(&s.by.member, "system"), place)? >= Steering::level(s.kind)),
    }
}
/// The pause that something was paused by, if it still holds it.
pub fn still(v: &View, id: &str, place: &Scope, about: &str) -> Result<Option<Steering>, Fault> {
    v.as_system("a pause counts for all work, whoever can see it", |v| {
        let s = v.get::<Steering>(&id.to_owned())?.filter(|s| s.holds(v.now()));
        Ok(s.filter(|s| s.own.contains(about) || s.agreed(place) == Some(true)))
    })
}
/// Why work that a pause covers does not go on, for whoever tries.
pub fn why_not(s: &Steering) -> String {
    let until = if s.until.is_some() { "It goes on at the time that was set, or when" } else { "It goes on when" };
    format!("Agent work for this is paused. {until} someone resumes it. See fleet.steering for {}.", s.id)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CoverIn {
    /// `initiative:ID`, `project:ID`, `team:ID`, `repo:ID` or `agent:ID`.
    pub of: String,
    /// What you mean to do. It decides what you have to be allowed to.
    pub kind: SteerKind,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Covered {
    #[serde(flatten)]
    pub work: Work,
    /// It takes effect at once, because you manage the place, started it, or answer for the agent.
    /// Otherwise someone who manages the place is asked.
    pub yours: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CoverOut {
    /// It is an agent that you decide over: a pause keeps it from doing anything here at all.
    pub itself: bool,
    /// Everything it covers that you can see, what goes on now first.
    pub work: Vec<Covered>,
    /// How much more there is in places that you cannot see.
    pub unseen: usize,
    /// Places that you can see and where someone else has to agree.
    pub asks: Vec<Scope>,
    /// How many more such places there are that you cannot see.
    pub asks_unseen: usize,
}
operation!(Cover: CoverIn => CoverOut, "fleet.covers", "What it would cover", "Shows which work of agents pausing, stopping or reprioritizing a goal, project, team, repository or agent would cover, and for which of it someone else has to agree. Changes nothing.");
impl Query for Cover {
    fn run(v: &View, i: CoverIn) -> Result<CoverOut, Fault> {
        let areas = v.service::<Steered>()?;
        target(v, &i.of)?;
        let level = Steering::level(i.kind);
        let (all, places) = v.as_system("what they cannot see is only counted", |v| {
            Ok(((areas.work)(v, &i.of)?, (areas.places)(v, &i.of)?))
        })?;
        let itself = i.kind != SteerKind::Priority && (areas.itself)(v, &i.of)?;
        let mut out = CoverOut { itself, work: Vec::new(), unseen: 0, asks: Vec::new(), asks_unseen: 0 };
        let mut ask: BTreeSet<Scope> = BTreeSet::new();
        for p in places.into_iter().chain(all.iter().map(|w| w.place.clone())) {
            if !itself && v.level(&p)? < level {
                ask.insert(p);
            }
        }
        for work in all {
            if v.level(&work.place)? < Level::Read {
                out.unseen += 1;
            } else {
                let yours = !ask.contains(&work.place) || (i.kind != SteerKind::Priority && (areas.own)(v, &work)?);
                out.work.push(Covered { yours, work });
            }
        }
        out.work.sort_by_key(|w| !w.work.now);
        for p in ask {
            if v.level(&p)? >= Level::Read { out.asks.push(p) } else { out.asks_unseen += 1 }
        }
        Ok(out)
    }
}
fn target(v: &View, of: &str) -> Result<Scope, Fault> {
    let place = (v.service::<Steered>()?.target)(v, of)?;
    place.ok_or_else(|| {
        Fault::not_found(
            "such goal, project, team, repository or agent. Write it as initiative:ID, project:ID, team:ID, repo:ID or agent:ID",
        )
    })
}
/// People steer. Whatever acts for one is held to what they gave it.
fn person(tx: &Tx) -> Result<(), Fault> {
    let me = tx.get::<Member>(&tx.actor().member.clone())?;
    if tx.actor().run.is_none() && me.is_some_and(|m| m.is_active_person()) {
        return Ok(());
    }
    Err(Fault::refuse(RefusalCode::Forbidden, "Only a person can steer the work of many agents. Ask one, and say why."))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SteerIn {
    /// `initiative:ID`, `project:ID`, `team:ID`, `repo:ID` or `agent:ID`.
    pub of: String,
    pub kind: SteerKind,
    /// Agents and people who are affected see it.
    pub why: String,
    /// For a pause: when it ends by itself, in milliseconds since 1970.
    #[serde(default)]
    pub until: Option<u64>,
    /// The new priority. 0 is urgent, 4 is lowest.
    #[serde(default)]
    pub priority: Option<u8>,
}
operation!(Steer: SteerIn => SteeringOut, "fleet.steer", "Steer agent work", "Pauses, stops or reprioritizes all agent work for a goal, project, team, repository or agent at once. It takes effect where you manage the place, for tasks you started, and for agents you answer for, and asks someone who manages the place for the rest. Machines of agents hold still with their files for up to two hours of a pause, and are free again after that. Work of people is left alone.", DESTRUCTIVE);
impl Command for Steer {
    fn run(tx: &mut Tx, i: SteerIn) -> Result<SteeringOut, Fault> {
        person(tx)?;
        let place = target(tx, &i.of)?;
        let why = i.why.trim().to_owned();
        if why.is_empty() || why.chars().count() > 500 {
            return Err(Fault::invalid("Say why, in up to 500 characters. Whoever is affected sees it."));
        }
        if (i.kind == SteerKind::Priority) != i.priority.is_some_and(|p| p <= 4) {
            return Err(Fault::invalid(
                "Give a priority from 0, urgent, to 4, lowest, to change priorities, and none otherwise.",
            ));
        }
        if i.until.is_some_and(|u| i.kind != SteerKind::Pause || u <= tx.now()) {
            return Err(Fault::invalid("Only a pause has a time at which it ends, and that is in the future."));
        }
        let areas = tx.service::<Steered>()?;
        let (work, places, may, hold) = (areas.work, areas.places, areas.own, areas.hold);
        let all_of_it = i.kind != SteerKind::Priority && (areas.itself)(tx, &i.of)?;
        let level = Steering::level(i.kind);
        let (all, work) = tx.as_system("places they cannot see are asked, and not named", |tx| {
            let mut all = places(tx, &i.of)?;
            let work = work(tx, &i.of)?;
            all.extend(work.iter().map(|w| w.place.clone()));
            Ok((all, work))
        })?;
        let mut own = BTreeSet::new();
        for w in work {
            if all_of_it || i.kind != SteerKind::Priority && tx.level(&w.place)? < level && may(tx, &w)? {
                own.insert(w.about);
            }
        }
        let mut asked = Vec::new();
        // Whoever decides over an agent asks nobody.
        for p in all.into_iter().filter(|_| !all_of_it) {
            let agreed = (tx.level(&p)? >= level).then_some(true);
            asked.push(Place { place: p, agreed, by: None, at: None });
        }
        if asked.is_empty() && !all_of_it && i.of.starts_with("agent:") {
            return Err(Fault::conflict(
                "This agent works on nothing now. What it may do later is up to the person who answers for it and to those who manage the organization. Ask one of them.",
            ));
        }
        let mut s = Steering {
            id: tx.new_id(),
            of: i.of,
            kind: i.kind,
            priority: i.priority,
            origin: tx.origin(&place, &[&why], None)?,
            why,
            by: tx.actor().author(),
            at: tx.now(),
            until: i.until,
            ended_at: None,
            ended_by: None,
            places: asked,
            told: Vec::new(),
            did: BTreeSet::new(),
            own,
            itself: all_of_it && i.kind == SteerKind::Pause,
            place,
        };
        tx.emit(&s.place, &s.subject(), &Begun { steering: s.id.clone(), kind: s.kind })?;
        tx.as_system("it takes effect where they manage the place, and asks for the rest", |tx| {
            for p in s.places.iter().filter(|p| p.agreed.is_none()) {
                tx.emit(&p.place, &s.subject(), &Asked { steering: s.id.clone(), place: p.place.clone() })?;
            }
            if let Some(until) = s.until {
                tx.at(OVER, &s.place, json!({ "steering": s.id }), until)?;
            }
            // Kept first, because work that is paused looks for what holds it.
            tx.put(&s)?;
            if s.itself {
                hold(tx, &s, true)?;
            }
            carry_out(tx, &mut s, None)?;
            tx.put(&s)
        })?;
        show(tx, s)
    }
}
/// Does it to the work it covers, in one place or in all where it takes effect.
fn carry_out(tx: &mut Tx, s: &mut Steering, only: Option<&Scope>) -> Result<(), Fault> {
    let (work, steer) = {
        let a = tx.service::<Steered>()?;
        (a.work, a.steer)
    };
    for w in work(tx, &s.of)? {
        let counts = s.agreed(&w.place) == Some(true) || s.own.contains(&w.about);
        if !counts || only.is_some_and(|p| w.place != *p) {
            continue;
        }
        if steer(tx, s, &w)? {
            s.did.insert(w.about.clone());
        }
        // An agent that can do nothing cannot say where it stands either.
        if s.itself {
            continue;
        }
        let Some((ticket, member)) = w.about.strip_prefix("ticket:").zip(w.member.clone()) else { continue };
        let (ticket, e) = (ticket.to_owned(), s.id.clone());
        s.told.retain(|t| t.ticket != ticket);
        s.told.push(Told { ticket: ticket.clone(), member: member.clone(), place: w.place.clone() });
        tx.emit(&w.place, &w.about, &ToldOf { steering: e, ticket, member, kind: s.kind, over: false })?;
    }
    Ok(())
}
/// Lets go on what it paused, in one place or everywhere, and touches nothing else.
fn let_go(tx: &mut Tx, s: &mut Steering, only: Option<&Scope>) -> Result<(), Fault> {
    let (held, release) = {
        let a = tx.service::<Steered>()?;
        (a.held, a.release)
    };
    for about in s.did.clone() {
        let Some(h) = held(tx, &about)? else { continue };
        if only.is_some_and(|p| h.place != *p || s.own.contains(&about)) {
            continue;
        }
        s.did.remove(&about);
        let other = paused_by(tx, &h.place, &h.about, h.member.as_deref())?.filter(|o| o.id != s.id);
        match rule::after(h.by, &s.id, other.as_ref().map(|o| o.id.clone())) {
            rule::Then::Stays => {}
            rule::Then::GoesOn => release(tx, &about, None)?,
            rule::Then::PassesTo(_) => {
                release(tx, &about, other.as_ref())?;
                if let Some(mut o) = other {
                    o.did.insert(about);
                    tx.put(&o)?;
                }
            }
        }
    }
    let over = |t: &&Told| only.is_none_or(|p| t.place == *p && !s.own.contains(&format!("ticket:{}", t.ticket)));
    for t in s.told.iter().filter(over) {
        let (steering, ticket, member) = (s.id.clone(), t.ticket.clone(), t.member.clone());
        let e = ToldOf { steering, ticket, member, kind: s.kind, over: true };
        tx.emit(&t.place, &format!("ticket:{}", t.ticket), &e)?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichSteering {
    pub steering: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SteeringOut {
    /// With only the places that you can see.
    pub steering: Steering,
    /// It is a pause and holds now.
    pub holds: bool,
    /// How many more places it covers that you cannot see.
    pub unseen: usize,
    /// Agents that were told and have not said since where they stand.
    pub not_caught_up: Vec<Told>,
    /// You can end the pause.
    pub can_resume: bool,
    /// Places where you can agree to it, or not.
    pub can_answer: Vec<Scope>,
}
fn show(v: &View, mut s: Steering) -> Result<SteeringOut, Fault> {
    let answered = v.service::<Steered>()?.answered;
    let mut can_answer = Vec::new();
    let (mut seen, mut unseen) = (Vec::new(), 0);
    for p in std::mem::take(&mut s.places) {
        let level = v.level(&p.place)?;
        if !s.is_over(v.now()) && level >= Steering::level(s.kind) && p.agreed.is_none() {
            can_answer.push(p.place.clone());
        }
        if level >= Level::Read { seen.push(p) } else { unseen += 1 }
    }
    s.places = seen;
    let mut not_caught_up = Vec::new();
    let mut told = Vec::new();
    for t in std::mem::take(&mut s.told) {
        if v.level(&t.place)? < Level::Read {
            continue;
        }
        if !answered(v, &t, s.at)? {
            not_caught_up.push(t.clone());
        }
        told.push(t);
    }
    s.told = told;
    s.did.clear();
    s.own.clear();
    Ok(SteeringOut {
        holds: s.holds(v.now()),
        can_resume: s.holds(v.now()) && may_end(v, &s)?,
        steering: s,
        unseen,
        not_caught_up,
        can_answer,
    })
}
impl Steering {
    fn is_over(&self, now: u64) -> bool {
        self.ended_at.is_some() || self.until.is_some_and(|u| now >= u)
    }
}
fn may_end(v: &View, s: &Steering) -> Result<bool, Fault> {
    let itself = v.service::<Steered>()?.itself;
    let me = v.get::<Member>(&v.actor().member.clone())?.is_some_and(|m| m.is_active_person());
    Ok(me && (s.by.member == v.actor().member || v.level(&s.place)? >= Level::Manage || itself(v, &s.of)?))
}
fn known(v: &View, id: &str) -> Result<Steering, Fault> {
    if let Some(s) = v.get::<Steering>(&id.to_owned())? {
        return Ok(s);
    }
    // Whoever is asked for a place may not see what it is for, and is shown that they are asked.
    let hidden = v.as_system("shown to those who are asked", |v| v.get::<Steering>(&id.to_owned()))?;
    if let Some(s) = hidden {
        for p in &s.places {
            if v.level(&p.place)? >= Steering::level(s.kind) {
                return Ok(s);
            }
        }
    }
    Err(Fault::not_found("such steering"))
}
operation!(Get: WhichSteering => SteeringOut, "fleet.steering", "Steering", "One action that steered the work of many agents: what it was, why, where it takes effect, and which agents have not said since where they stand.");
impl Query for Get {
    fn run(v: &View, i: WhichSteering) -> Result<SteeringOut, Fault> {
        let s = known(v, &i.steering)?;
        show(v, s)
    }
}

#[derive(Default, Serialize, Deserialize, JsonSchema)]
pub struct SteeringsIn {
    /// Only for this goal, project, team, repository or agent.
    #[serde(default)]
    pub of: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SteeringsOut {
    /// Pauses that hold, and what waits for someone to agree.
    pub open: Vec<SteeringOut>,
    /// The latest that are over, newest first.
    pub past: Vec<SteeringOut>,
}
operation!(List: SteeringsIn => SteeringsOut, "fleet.steerings", "Steered work", "Pauses of the work of many agents that hold now, what waits for someone to agree, and what was done lately.");
impl Query for List {
    fn run(v: &View, i: SteeringsIn) -> Result<SteeringsOut, Fault> {
        let fits = |s: &Steering| i.of.as_ref().is_none_or(|of| *of == s.of);
        let ids: Vec<String> = v.as_system("each is read again as whoever asks", |v| {
            Ok(v.by::<Steering>("open", &(), None, usize::MAX)?.items.into_iter().map(|s| s.id).collect())
        })?;
        let mut open = Vec::new();
        for id in ids {
            match known(v, &id) {
                Ok(s) if fits(&s) && !s.is_over(v.now()) => open.push(show(v, s)?),
                Ok(_) | Err(Fault::Refused(_)) => {}
                Err(e) => return Err(e),
            }
        }
        let mut past = Vec::new();
        for s in v.by::<Steering>("newest", &(), None, PAST * 5)?.items {
            if fits(&s) && (s.is_over(v.now()) || !s.is_open()) && past.len() < PAST {
                past.push(show(v, s)?);
            }
        }
        Ok(SteeringsOut { open, past })
    }
}

operation!(Resume: WhichSteering => SteeringOut, "fleet.resume", "Resume agent work", "Ends a pause of the work of many agents. Only what that pause stopped goes on. What a budget or someone else stopped stays as it is.");
impl Command for Resume {
    fn run(tx: &mut Tx, i: WhichSteering) -> Result<SteeringOut, Fault> {
        person(tx)?;
        let mut s = known(tx, &i.steering)?;
        if !s.holds(tx.now()) {
            return Err(Fault::conflict("This is not a pause that holds now, so there is nothing to resume."));
        }
        if !may_end(tx, &s)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Whoever paused this can resume it, or someone who manages what it is about. If you manage one of its places, take back your agreement there.",
            ));
        }
        let by = Some(tx.actor().author());
        tx.as_system("decided above", |tx| end(tx, &mut s, by))?;
        show(tx, s)
    }
}
fn end(tx: &mut Tx, s: &mut Steering, by: Option<Author>) -> Result<(), Fault> {
    (s.ended_at, s.ended_by) = (Some(tx.now()), by);
    // Kept first, so that nothing finds itself still held by it.
    tx.put(s)?;
    if s.itself {
        (tx.service::<Steered>()?.hold)(tx, s, false)?;
    }
    let_go(tx, s, None)?;
    tx.put(s)?;
    tx.emit(&s.place, &s.subject(), &Ended { steering: s.id.clone() })
}
/// The time that was set for a pause has come.
pub fn over(tx: &mut Tx, due: &Value) -> Result<(), Fault> {
    let id = due["steering"].as_str().unwrap_or_default().to_owned();
    match tx.get::<Steering>(&id)? {
        Some(mut s) if s.ended_at.is_none() => end(tx, &mut s, None),
        _ => Ok(()),
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AnswerSteerIn {
    pub steering: String,
    pub place: Scope,
    /// False to leave the work there as it is, or to let it go on again.
    pub agree: bool,
}
operation!(Answer: AnswerSteerIn => SteeringOut, "fleet.answer_steer", "Agree to steering", "Agrees to steering the work of agents in a place that you manage, or does not. While a pause holds you can change your answer for your place.");
impl Command for Answer {
    fn run(tx: &mut Tx, i: AnswerSteerIn) -> Result<SteeringOut, Fault> {
        person(tx)?;
        let mut s = known(tx, &i.steering)?;
        tx.require(&i.place, Steering::level(s.kind))?;
        if s.is_over(tx.now()) {
            return Err(Fault::conflict("This is over, so there is nothing to agree to any more."));
        }
        let (by, at) = (tx.actor().author(), tx.now());
        let Some(p) = s.places.iter_mut().find(|p| p.place == i.place) else {
            return Err(Fault::not_found("such place among those it covers"));
        };
        let before = p.agreed;
        if before == Some(i.agree) || (before == Some(true) && s.kind != SteerKind::Pause) {
            return Err(Fault::conflict("This was decided already."));
        }
        (p.agreed, p.by, p.at) = (Some(i.agree), Some(by), Some(at));
        tx.as_system("whoever manages the place decided", |tx| {
            tx.put(&s)?;
            match i.agree {
                true => carry_out(tx, &mut s, Some(&i.place))?,
                false if before == Some(true) => let_go(tx, &mut s, Some(&i.place))?,
                false => {}
            }
            tx.put(&s)?;
            let e =
                Answered { steering: s.id.clone(), place: i.place.clone(), agreed: i.agree, to: s.by.member.clone() };
            tx.emit(&s.place, &s.subject(), &e)
        })?;
        show(tx, s)
    }
}
