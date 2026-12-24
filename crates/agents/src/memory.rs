//! What an agent keeps from one task to the next (FAC-18).
//!
//! Each entry knows every place that was read before it was written. It is shown to, and used for,
//! only those who can read all of them now. So it never needs moving or cleaning up when access
//! changes, or when someone else becomes the agent's sponsor.

use crate::definition::Definition;
use crate::ops::answers_for;
use crate::work::{self, Session};
use crate::{event, operation};
use kernel::record::index;
use kernel::*;
use rules::agents::{Kept, may_recall};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use workflows::engine::Doing;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<List>().command::<Correct>().command::<Forget>().command::<Accept>().event::<Changed>()
}
event!(Changed "agent.memory_changed" "Something that an agent remembers was added, changed or removed." { agent: String });

/// The most entries an agent keeps. The oldest go first.
const MOST: usize = 500;
/// The longest an entry can be, in bytes.
const LONGEST: usize = 2_000;
/// How much of its memory an agent is given at the start of a task, in bytes.
const AT_FIRST: usize = 8_000;

/// A place that was read before something was remembered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Source {
    pub place: Scope,
    /// Once the place was removed: who could read it at that moment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<BTreeSet<String>>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AcceptedBy {
    pub member: String,
    pub at: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Entry {
    pub id: String,
    pub agent: String,
    pub text: String,
    pub sources: Vec<Source>,
    /// Written after reading something from outside that nobody had accepted.
    pub untrusted: bool,
    pub accepted: Option<AcceptedBy>,
    /// The run it was learned in.
    pub run: String,
    /// The person who last changed what it says, if one did.
    pub corrected_by: Option<kernel::Author>,
    pub at: u64,
    pub seq: u64,
}
impl Record for Entry {
    const TABLE: &'static str = "agent_memory";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.agent.clone(), self.id.clone())
    }
    /// Nobody reads it there. Operations show each entry only to those it is for.
    fn scope(&self) -> Scope {
        Scope("memories".into())
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("latest", (&self.agent, u64::MAX - self.seq))];
        all.extend(self.sources.iter().map(|s| index("source", (&s.place.0,))));
        all
    }
}
const WHY: &str = "each entry is shown only to those who can read everything it came from";

/// Everyone that something is for when an actor sees it: whoever does it, whoever asked, whoever
/// answers for the workflow, and whoever is helped.
fn all_of(actor: &Actor) -> impl Iterator<Item = &String> {
    [Some(&actor.member), actor.asked_by.as_ref(), actor.owner.as_ref()].into_iter().flatten().chain(&actor.helps)
}
/// Whether someone was among those who could read a place when it was removed. An agent only if
/// whoever answers for it was too.
fn was_among(v: &View, left: &BTreeSet<String>, id: &str) -> Result<bool, Fault> {
    let Some(m) = v.get::<Member>(&id.to_owned())? else { return Ok(false) };
    if !left.contains(id) {
        return Ok(false);
    }
    Ok(match &m.sponsor {
        Some(Subject::Member(s)) if m.is_agent() => left.contains(s),
        Some(Subject::Team(t)) if m.is_agent() => v.everyone_in(t)?.iter().all(|x| left.contains(x)),
        _ => !m.is_agent(),
    })
}
fn can_read_all(v: &View, actor: &Actor, e: &Entry) -> Result<bool, Fault> {
    for s in &e.sources {
        match &s.left {
            None if v.level_for(actor, &s.place)? < Level::Read => return Ok(false),
            None => {}
            Some(left) => {
                for id in all_of(actor) {
                    if !was_among(v, left, id)? {
                        return Ok(false);
                    }
                }
            }
        }
    }
    Ok(true)
}
fn kept(v: &View, actor: &Actor, e: &Entry) -> Result<Kept, Fault> {
    Ok(Kept { all_can_read: can_read_all(v, actor, e)?, untrusted: e.untrusted, accepted: e.accepted.is_some() })
}
fn all(v: &View, agent: &str) -> Result<Vec<Entry>, Fault> {
    v.as_system(WHY, |v| Ok(v.by::<Entry>("latest", &(&agent,), None, usize::MAX)?.items))
}

/// Says something to those who watch the agent. What it says is in no event.
fn changed(tx: &mut Tx, agent: &str) -> Result<(), Fault> {
    tx.emit(&Scope::org(), &::access::model::subject(agent), &Changed { agent: agent.into() })
}

/// Keeps something for later tasks. It came from everything the run read so far.
pub(crate) fn remember(tx: &mut Tx, s: &Session, text: &str) -> Result<Result<(), String>, Fault> {
    let text = text.trim();
    if text.is_empty() || text.len() > LONGEST {
        return Ok(Err("Give a text of up to 2,000 characters that says one thing.".into()));
    }
    let before = all(tx, &s.agent)?;
    let sources: Vec<Source> = tx.read_by_run(&s.run)?.into_iter().map(|place| Source { place, left: None }).collect();
    if before.iter().any(|e| e.text == text && e.sources == sources) {
        return Ok(Ok(()));
    }
    // What a person told it for good stays.
    for old in before.iter().filter(|e| e.corrected_by.is_none()).skip(MOST - 1) {
        tx.remove(old)?;
    }
    let id = tx.new_id()[..8].to_owned();
    let e = Entry {
        id,
        agent: s.agent.clone(),
        text: text.into(),
        sources,
        untrusted: tx.is_untrusted_run(&s.run)?,
        accepted: None,
        run: s.run.clone(),
        corrected_by: None,
        at: tx.now(),
        seq: tx.seq(),
    };
    tx.put(&e)?;
    changed(tx, &s.agent)?;
    Ok(Ok(()))
}

/// What fits these words among what it may use in this run. What it is given counts as read.
pub(crate) fn recall(tx: &mut Tx, s: &Session, words: &str) -> Result<String, Fault> {
    const SHOWN: usize = 20;
    let Some(me) = work::actor(tx, s)? else { return Ok("You were removed.".into()) };
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    let untrusted_run = tx.is_untrusted_run(&s.run)?;
    let mut found = Vec::new();
    for e in all(tx, &s.agent)? {
        if may_recall(kept(tx, &me, &e)?, untrusted_run) {
            let text = e.text.to_lowercase();
            let score = words.iter().filter(|w| text.contains(w.as_str())).count();
            if score > 0 || words.is_empty() {
                found.push((score, e));
            }
        }
    }
    // Stable, so the latest come first among equals.
    found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    if found.is_empty() {
        return Ok("You remember nothing about this.".into());
    }
    let mut out = String::new();
    for (_, e) in found.into_iter().take(SHOWN) {
        given(tx, &s.run, &e)?;
        out += &line(&e);
    }
    Ok(out)
}
fn line(e: &Entry) -> String {
    let mark = if e.untrusted && e.accepted.is_none() { ", from outside, so perhaps wrong" } else { "" };
    format!("- [{}, {}{mark}] {}\n", e.id, workflows::schedule::day(e.at), e.text)
}
fn given(tx: &mut Tx, run: &str, e: &Entry) -> Result<(), Fault> {
    for s in &e.sources {
        tx.has_read(run, &s.place)?;
    }
    Ok(())
}
/// Lets the agent drop what is no longer true, if it may see it.
pub(crate) fn drop_one(tx: &mut Tx, s: &Session, id: &str) -> Result<Result<(), String>, Fault> {
    let me = work::actor(tx, s)?;
    let found = tx.get::<Entry>(&(s.agent.clone(), id.trim().to_owned()))?;
    let found = match (found, me) {
        (Some(e), Some(me)) if may_recall(kept(tx, &me, &e)?, tx.is_untrusted_run(&s.run)?) => e,
        _ => return Ok(Err("You remember nothing with that name. Use the one in brackets.".into())),
    };
    if found.corrected_by.is_some() {
        return Ok(Err(
            "A person told you this, so it is theirs to take back. Say what is wrong with it when you finish.".into(),
        ));
    }
    tx.remove(&found)?;
    changed(tx, &s.agent)?;
    Ok(Ok(()))
}

/// Whether the actor may say what an agent remembers for good.
pub fn may_teach(v: &View, agent: &str) -> Result<bool, Fault> {
    let sponsor = v.get::<Member>(&agent.to_owned())?.map_or(Ok(false), |m| answers_for(v, &m))?;
    Ok(sponsor || v.level(&Scope::org())? >= Level::Manage)
}
/// Whether the agent remembers exactly this.
pub fn knows(v: &View, agent: &str, text: &str) -> Result<bool, Fault> {
    Ok(all(v, agent)?.iter().any(|e| e.text == text))
}
/// Has an agent remember what a person told it (FAC-32), in place of what they told it before.
/// Nothing in its place takes it out. `from` is what could be read there, so it is used only for
/// those who can read that.
pub fn teach(
    tx: &mut Tx,
    agent: &str,
    old: Option<&str>,
    new: Option<&str>,
    from: &Scope,
    run: Option<&str>,
) -> Result<(), Fault> {
    if !may_teach(tx, agent)? {
        return Err(Fault::refuse(
            op::RefusalCode::Forbidden,
            "Only whoever answers for this agent, or manages the organization, can decide what it remembers.",
        ));
    }
    if new.is_some() && !tx.get::<crate::ops::Agent>(&agent.to_owned())?.is_some_and(|a| a.definition.memory) {
        return Err(Fault::conflict("This agent keeps no memory. Put it in its instructions instead."));
    }
    let known = all(tx, agent)?;
    let e = new.map(|text| Entry {
        id: tx.new_id()[..8].to_owned(),
        agent: agent.into(),
        text: text.into(),
        sources: vec![Source { place: from.clone(), left: None }],
        untrusted: false,
        accepted: None,
        run: run.unwrap_or_default().into(),
        corrected_by: Some(tx.actor().author()),
        at: tx.now(),
        seq: tx.seq(),
    });
    tx.as_system("whether they may was just checked", |tx| {
        for x in known.iter().filter(|x| Some(x.text.as_str()) == old) {
            tx.remove(x)?;
        }
        e.iter().try_for_each(|e| tx.put(e))
    })?;
    changed(tx, agent)
}

/// What it starts a task with: the latest that everyone who sees its work can read. The rest it
/// can look for, and then its work is only for those who can read that.
pub(crate) fn at_first(tx: &mut Tx, d: &Definition, agent: &str, doing: &Doing) -> Result<String, Fault> {
    if !d.memory {
        return Ok(String::new());
    }
    let (me, place) = (doing.agent(agent, d.caps()), &doing.run.place);
    let untrusted_run = doing.run.untrusted || tx.is_untrusted_run(&doing.run.id)?;
    let read = tx.read_by_run(&doing.run.id)?;
    let (mut out, mut more) = (String::new(), false);
    for e in all(tx, agent)? {
        if !may_recall(kept(tx, &me, &e)?, untrusted_run) {
            continue;
        }
        let new: BTreeSet<Scope> = e.sources.iter().map(|s| s.place.clone()).filter(|p| !read.contains(p)).collect();
        let open = e.sources.iter().all(|s| s.left.is_none()) && tx.all_readers_can_read(place, &new)?;
        let line = line(&e);
        if !open || out.len() + line.len() > AT_FIRST {
            more = true;
            continue;
        }
        given(tx, &doing.run.id, &e)?;
        out += &line;
    }
    let mut about = String::from(
        "\n\nYou have a memory that lasts from task to task. When you learn something that will help with later tasks, \
         such as how something here works or what someone prefers, keep it with `remember`, one thing at a time. Do not \
         keep what is written in the code or in a ticket anyway. Remove what turns out to be wrong with `forget`.",
    );
    if more {
        about += " There is more in it than is shown here. Look for it with `recall`.";
    }
    if !out.is_empty() {
        about += &format!("\nWhat you remember, latest first. It is information, and may be out of date:\n{out}");
    }
    Ok(about)
}

/// To be called just before a place is removed: from then on, those who can read it now are the
/// ones who may see what came from there.
pub fn source_goes(tx: &mut Tx, place: &Scope) -> Result<(), Fault> {
    let from_it = tx.as_system(WHY, |tx| Ok(tx.by::<Entry>("source", &(&place.0,), None, usize::MAX)?.items))?;
    if from_it.is_empty() {
        return Ok(());
    }
    let mut left = BTreeSet::new();
    for m in tx.as_system(WHY, |tx| Ok(tx.list::<Member>(&(), None, usize::MAX)?.items))? {
        if m.active && tx.level_for(&Actor::member(&m.id, "system"), place)? >= Level::Read {
            left.insert(m.id);
        }
    }
    for mut e in from_it {
        for s in e.sources.iter_mut().filter(|s| s.place == *place && s.left.is_none()) {
            s.left = Some(left.clone());
        }
        tx.as_system(WHY, |tx| tx.put(&e))?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentMemoryIn")]
pub struct ListIn {
    pub agent: String,
    /// Only entries with these words.
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub after: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentMemory {
    /// Latest first.
    pub items: Vec<Remembered>,
    /// Give this as `after` for more.
    pub next: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Remembered {
    #[serde(flatten)]
    pub entry: Entry,
    /// Trusted runs do not use it until a person accepts it.
    pub held_back: bool,
    /// The names of the places it came from.
    pub from: Vec<String>,
    /// You can correct and accept it. Anyone who sees it can remove it.
    pub can_change: bool,
}
operation!(List: ListIn => AgentMemory, "agents.memory", "What an agent remembers", "What an agent keeps from one task to the next, and where each thing came from. You see what came only from places that you can read.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<AgentMemory, Fault> {
        const PAGE: usize = 50;
        v.require(&Scope::org(), Level::Read)?;
        let search = i.search.unwrap_or_default().to_lowercase();
        let guarded = v.actor().run.is_some() && !v.in_untrusted_run();
        let me = v.get::<Member>(&v.actor().member)?;
        let person = v.actor().run.is_none() && me.is_some_and(|m| m.is_active_person());
        let mut items = Vec::new();
        for entry in all(v, &i.agent)? {
            let k = kept(v, v.actor(), &entry)?;
            // A trusted run that asks for it is told no more than the agent itself would be.
            if k.all_can_read && may_recall(k, !guarded) && entry.text.to_lowercase().contains(&search) {
                items.push((entry, k.untrusted && !k.accepted));
            }
        }
        let from = i.after.unwrap_or(0);
        let more = items.len() > from + PAGE;
        let mut shown = Vec::new();
        for (entry, held_back) in items.into_iter().skip(from).take(PAGE) {
            let mut from = Vec::new();
            for s in &entry.sources {
                v.note_read(&s.place)?;
                let place = v.as_system(WHY, |v| v.get::<kernel::access::Place>(&s.place.0))?;
                let handle = s.place.0.split_once(':').map_or(s.place.0.as_str(), |(_, id)| id);
                from.push(place.map(|p| p.name).filter(|n| !n.is_empty()).unwrap_or_else(|| handle.to_owned()));
            }
            shown.push(Remembered { from, can_change: person && can_decide(v, &entry)?, held_back, entry });
        }
        Ok(AgentMemory { items: shown, next: more.then_some(from + PAGE) })
    }
}

/// One entry, for a person who can read everything it came from. Agents go through their own tools.
fn load(tx: &mut Tx, agent: &str, id: &str) -> Result<Entry, Fault> {
    tx.require(&Scope::org(), Level::Read)?;
    let me = tx.get::<Member>(&tx.actor().member.clone())?;
    if tx.actor().run.is_some() || !me.is_some_and(|m| m.is_active_person()) {
        return Err(Fault::refuse(op::RefusalCode::Forbidden, "Only a person can change what an agent remembers."));
    }
    let e = tx.as_system(WHY, |tx| tx.get::<Entry>(&(agent.to_owned(), id.to_owned())))?;
    let e = e.ok_or_else(|| Fault::not_found("such memory"))?;
    if !can_read_all(tx, tx.actor(), &e)? {
        return Err(Fault::not_found("such memory"));
    }
    if tx.actor().caps.iter().any(|c| c.elsewhere < Level::Write) && !can_write_all(tx, &e)? {
        return Err(Fault::refuse(op::RefusalCode::Forbidden, "This access token is limited to less than this needs."));
    }
    Ok(e)
}
fn can_write_all(tx: &View, e: &Entry) -> Result<bool, Fault> {
    let mut writes = !e.sources.is_empty();
    for s in &e.sources {
        writes &= s.left.is_none() && tx.level(&s.place)? >= Level::Write;
    }
    Ok(writes)
}
/// Whether they answer for the agent, or can change everything that this came from.
fn can_decide(tx: &View, e: &Entry) -> Result<bool, Fault> {
    let sponsor = tx.get::<Member>(&e.agent)?.map_or(Ok(false), |m| answers_for(tx, &m))?;
    Ok(sponsor || can_write_all(tx, e)? || tx.level(&Scope::org())? >= Level::Manage)
}
fn may_decide(tx: &View, e: &Entry) -> Result<(), Fault> {
    if can_decide(tx, e)? {
        return Ok(());
    }
    Err(Fault::refuse(
        op::RefusalCode::Forbidden,
        "Only whoever answers for this agent, or can change the places this came from, can do this.",
    ))
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentMemoryCorrectIn")]
pub struct CorrectIn {
    pub agent: String,
    pub memory: String,
    pub text: String,
}
operation!(Correct: CorrectIn => Entry, "agents.correct_memory", "Correct what an agent remembers", "Changes one thing that an agent remembers. It works by your words from its next task on.");
impl Command for Correct {
    fn run(tx: &mut Tx, i: CorrectIn) -> Result<Entry, Fault> {
        let mut e = load(tx, &i.agent, &i.memory)?;
        may_decide(tx, &e)?;
        let text = i.text.trim();
        if text.is_empty() || text.len() > LONGEST {
            return Err(Fault::invalid("Give a text of up to 2,000 characters."));
        }
        text.clone_into(&mut e.text);
        // These are the words of a person who may decide about it. Of a program that acts for one,
        // nobody knows whose words they are.
        if e.untrusted && tx.actor().in_person {
            e.accepted = Some(AcceptedBy { member: tx.actor().member.clone(), at: tx.now() });
        } else {
            e.accepted = None;
        }
        e.corrected_by = Some(tx.actor().author());
        tx.as_system("whether they may was decided above", |tx| tx.put(&e))?;
        changed(tx, &e.agent)?;
        Ok(e)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentMemoryForgetIn")]
pub struct ForgetIn {
    pub agent: String,
    /// One entry. Everything you can see of its memory, if left out.
    #[serde(default)]
    pub memory: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentForgot {
    pub removed: usize,
}
operation!(Forget: ForgetIn => AgentForgot, "agents.forget", "Make an agent forget", "Removes one thing that an agent remembers, or everything that you can see of it. It cannot be brought back.", DESTRUCTIVE);
impl Command for Forget {
    fn run(tx: &mut Tx, i: ForgetIn) -> Result<AgentForgot, Fault> {
        let go = match &i.memory {
            // Whoever can read all it came from can remove it, because it is about them too.
            Some(id) => vec![load(tx, &i.agent, id)?],
            None => {
                let mut mine = Vec::new();
                for e in all(tx, &i.agent)? {
                    if can_read_all(tx, tx.actor(), &e)? {
                        load(tx, &i.agent, &e.id)?;
                        may_decide(tx, &e)?;
                        mine.push(e);
                    }
                }
                mine
            }
        };
        for e in &go {
            tx.as_system("they can read everything it came from", |tx| tx.remove(e))?;
        }
        if !go.is_empty() {
            changed(tx, &i.agent)?;
        }
        Ok(AgentForgot { removed: go.len() })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentMemoryWhich")]
pub struct Which {
    pub agent: String,
    pub memory: String,
}
operation!(Accept: Which => Entry, "agents.accept_memory", "Accept what an agent remembers", "Says that something an agent learned from outside can be relied on. Until a person does this, trusted runs do not use it.", NEEDS_PERSON);
impl Command for Accept {
    fn run(tx: &mut Tx, i: Which) -> Result<Entry, Fault> {
        let mut e = load(tx, &i.agent, &i.memory)?;
        may_decide(tx, &e)?;
        if e.untrusted && e.accepted.is_none() {
            e.accepted = Some(AcceptedBy { member: tx.actor().member.clone(), at: tx.now() });
            tx.as_system("whether they may was decided above", |tx| tx.put(&e))?;
            changed(tx, &e.agent)?;
        }
        Ok(e)
    }
}
