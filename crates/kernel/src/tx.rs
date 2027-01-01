//! How areas read and change state. Access is checked here, on every record, and nowhere else.

use crate::access::{
    self, Actor, Client, Copy, Decided, Grant, LetIn, Member, Organization, Place, Scope, Subject, Taken, TeamMember,
    Within,
};
use crate::event::{Event, EventType};
use crate::fields;
use crate::key::{KeyPart, encode};
use crate::log::{LogRecord, sha256_hex};
use crate::op::{Fault, Refusal, RefusalCode, Registry, Run};
use crate::outbox::Effect;
use crate::record::{Record, primary, primary_prefix, secondary};
use crate::service::Services;
use crate::store::{Pairs, Snapshot, StoreError};
use crate::trust::{Acceptance, How, Origin, Untrusted};
use crate::watch::{Footprint, Stretch};
use rules::access::{self as rule, Action, Level, Missing};
use rules::trust::{self, Accepting, Writing};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Bound, Deref};
use std::rc::Rc;

type Layer = BTreeMap<Vec<u8>, Option<Vec<u8>>>;

/// Some of the results, and where to continue from if there are more.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Page<T> {
    pub items: Vec<T>,
    /// Pass as `after` to get the next page. Absent when this is the last one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

/// Unchecked state: a snapshot, the commands already accepted in this commit, and the changes of
/// the command now running. Private to the kernel.
pub(crate) struct State<'a> {
    realm: &'a str,
    snapshot: &'a dyn Snapshot,
    services: &'a Services,
    accepted: RefCell<Layer>,
    pending: RefCell<Layer>,
    read: RefCell<BTreeMap<Vec<u8>, Option<Vec<u8>>>>,
    /// Scans already made. The snapshot does not change, so commands
    /// that share a commit share these too.
    scanned: RefCell<BTreeMap<Asked, Rc<Pairs>>>,
    /// For each part of an index, how many records to read at once the next time one is missing.
    ahead: RefCell<BTreeMap<Vec<u8>, usize>>,
    /// The teams of those who were asked about, by themselves and through others. Someone can be in a
    /// thousand, and every decision about them needs all.
    teams: RefCell<BTreeMap<String, Rc<Vec<String>>>>,
    /// What was made here, by its identifier. Nothing about it is stored yet, so nobody asks.
    made: RefCell<BTreeSet<Vec<u8>>>,
    /// Whether anyone asked where the log ends.
    log: Cell<bool>,
}
/// A scan's prefix, start and limit.
type Asked = (Vec<u8>, Option<Vec<u8>>, usize);

/// Scans ask for a multiple of this many, so that nearly equal ones can be shared.
const BLOCK: usize = 64;

const PAGE: usize = 256;

/// Where it is kept where the log ends.
pub(crate) const HEAD: &str = "head";

impl<'a> State<'a> {
    pub fn new(realm: &'a str, snapshot: &'a dyn Snapshot, services: &'a Services) -> Self {
        State {
            realm,
            snapshot,
            services,
            accepted: RefCell::default(),
            pending: RefCell::default(),
            read: RefCell::default(),
            scanned: RefCell::default(),
            ahead: RefCell::default(),
            teams: RefCell::default(),
            made: RefCell::default(),
            log: Cell::default(),
        }
    }
    pub fn accept(&self) {
        self.accepted.borrow_mut().append(&mut self.pending.borrow_mut());
    }
    pub fn discard(&self) {
        self.pending.borrow_mut().clear();
        self.teams.borrow_mut().clear();
    }
    /// What the command now running has changed so far, to go back to with [`State::back_to`].
    fn so_far(&self) -> Layer {
        self.pending.borrow().clone()
    }
    fn back_to(&self, so_far: Layer) {
        *self.pending.borrow_mut() = so_far;
        self.teams.borrow_mut().clear();
    }
    /// Everything that was read, for a state that nothing was written to.
    pub fn into_footprint(self) -> Footprint {
        // Every commit moves the head on. Whoever needs to know that asks for it.
        let head = encode(HEAD);
        let keys = self.read.into_inner().into_keys().filter(|k| *k != head).collect();
        let stretch = |((prefix, after, size), found): (Asked, Rc<Pairs>)| {
            let last = found.last().filter(|_| found.len() == size).map(|(k, _)| k.clone());
            Stretch { prefix, after, last }
        };
        let scans = self.scanned.into_inner().into_iter().map(stretch).collect();
        Footprint { keys, scans, log: self.log.get() }
    }
    fn log(&self, after: u64, limit: usize) -> Result<Vec<LogRecord>, StoreError> {
        self.log.set(true);
        self.snapshot.log(after, limit)
    }
    fn log_by(&self, member: &str, before: u64, limit: usize) -> Result<Vec<LogRecord>, StoreError> {
        self.log.set(true);
        self.snapshot.log_by(member, before, limit)
    }
    pub fn into_writes(self) -> Layer {
        self.accepted.into_inner()
    }

    pub fn get_raw(&self, key: &[u8]) -> Result<Option<Vec<u8>>, StoreError> {
        for layer in [&self.pending, &self.accepted, &self.read] {
            if let Some(v) = layer.borrow().get(key) {
                return Ok(v.clone());
            }
        }
        let found = if self.is_of_new(key) { None } else { self.snapshot.get(key)? };
        self.read.borrow_mut().insert(key.to_vec(), found.clone());
        Ok(found)
    }
    /// Says that nothing is stored under a key, for whoever knows without asking.
    fn is_free(&self, key: Vec<u8>) {
        debug_assert!(self.snapshot.get(&key).is_ok_and(|v| v.is_none()), "something is stored there");
        self.read.borrow_mut().entry(key).or_insert(None);
    }
    /// Whether a key, or all with a prefix, are about something that was only made in this commit.
    fn is_of_new(&self, key: &[u8]) -> bool {
        let made = self.made.borrow();
        let is = !made.is_empty() && crate::record::is_about(key, |id| made.contains(id));
        debug_assert!(!is || self.snapshot.scan(key, None, 1).is_ok_and(|v| v.is_empty()), "it was there before");
        is
    }
    /// What was there before the command that is being carried out.
    fn before_raw(&self, key: &[u8]) -> Result<Option<Vec<u8>>, StoreError> {
        if !self.pending.borrow().contains_key(key) {
            return self.get_raw(key);
        }
        match self.accepted.borrow().get(key) {
            Some(v) => Ok(v.clone()),
            None => self.snapshot.get(key),
        }
    }
    pub fn put_raw(&self, key: Vec<u8>, value: Option<Vec<u8>>) {
        if access::is_about_teams(&key) {
            self.teams.borrow_mut().clear();
        }
        self.pending.borrow_mut().insert(key, value);
    }
    /// What `find` gives, asked once for each member as long as no team changes.
    pub fn teams_once(
        &self,
        member: &str,
        find: impl FnOnce() -> Result<Vec<String>, Fault>,
    ) -> Result<Rc<Vec<String>>, Fault> {
        if let Some(known) = self.teams.borrow().get(member) {
            return Ok(Rc::clone(known));
        }
        let found = Rc::new(find()?);
        self.teams.borrow_mut().insert(member.to_owned(), Rc::clone(&found));
        Ok(found)
    }
    pub fn scan_raw(&self, prefix: &[u8], after: Option<&[u8]>, limit: usize) -> Result<Pairs, StoreError> {
        let (accepted, pending) = (self.accepted.borrow(), self.pending.borrow());
        let from = match after.filter(|a| *a > prefix) {
            Some(a) => Bound::Excluded(a),
            None => Bound::Included(prefix),
        };
        let mut accepted = accepted.range::<[u8], _>((from, Bound::Unbounded)).peekable();
        let mut pending = pending.range::<[u8], _>((from, Bound::Unbounded)).peekable();

        // What is stored is read a block at a time, because any number of keys can be removed since.
        let size = limit.max(BLOCK).div_ceil(BLOCK).saturating_mul(BLOCK);
        let mut block = self.block(prefix, after, size)?;
        let mut at = 0;
        let mut found = Vec::new();
        while found.len() < limit {
            if at == block.len() && at == size {
                let last = block.last().map(|(k, _)| k.clone());
                block = self.block(prefix, last.as_deref(), size)?;
                at = 0;
            }
            let heads = [
                pending.peek().map(|(k, _)| k.as_slice()).filter(|k| k.starts_with(prefix)),
                accepted.peek().map(|(k, _)| k.as_slice()).filter(|k| k.starts_with(prefix)),
                block.get(at).map(|(k, _)| k.as_slice()),
            ];
            let Some(key) = heads.into_iter().flatten().min().map(<[u8]>::to_vec) else { break };
            // The latest change to a key is the one that counts.
            let mut value = None;
            if let Some((_, v)) = block.get(at).filter(|(k, _)| *k == key) {
                value = Some(v.clone());
                at += 1;
            }
            for layer in [&mut accepted, &mut pending] {
                if let Some((_, v)) = layer.next_if(|(k, _)| **k == key) {
                    value.clone_from(v);
                }
            }
            if let Some(v) = value {
                found.push((key, v));
            }
        }
        Ok(found)
    }
    /// Reads records that an index points to, all in one trip, unless they are known already.
    pub fn read_ahead(&self, keys: &mut dyn Iterator<Item = &Vec<u8>>) -> Result<(), StoreError> {
        let unknown = |k: &&Vec<u8>| {
            let layers = [&self.pending, &self.accepted, &self.read];
            !layers.iter().any(|layer| layer.borrow().contains_key(*k))
        };
        let keys: Vec<Vec<u8>> = keys.filter(unknown).cloned().collect();
        if keys.len() < 2 {
            return Ok(());
        }
        let found = self.snapshot.get_many(&keys)?;
        let mut read = self.read.borrow_mut();
        read.extend(keys.into_iter().map(|k| (k, None)));
        read.extend(found.into_iter().map(|(k, v)| (k, Some(v))));
        Ok(())
    }
    /// Before the first of these records is read: reads them all, and more of what follows them in
    /// the index each time that happens. A single look costs no more than what it asked for, and a
    /// thousand commands that share a commit do not make a thousand trips.
    fn prepare(&self, prefix: &[u8], after: Option<&[u8]>, pairs: &[(Vec<u8>, Vec<u8>)]) -> Result<(), StoreError> {
        let Some((_, first)) = pairs.first() else { return Ok(()) };
        if [&self.pending, &self.accepted, &self.read].iter().any(|layer| layer.borrow().contains_key(first)) {
            return self.read_ahead(&mut pairs.iter().map(|(_, k)| k));
        }
        let ahead = self.ahead.borrow().get(prefix).copied().unwrap_or(1);
        self.ahead.borrow_mut().insert(prefix.to_vec(), (ahead * 4).min(BLOCK));
        if ahead <= pairs.len() {
            return self.read_ahead(&mut pairs.iter().map(|(_, k)| k));
        }
        self.read_ahead(&mut self.scan_raw(prefix, after, ahead)?.iter().map(|(_, k)| k))
    }
    /// Stored pairs, shared by all the commands of one commit.
    fn block(&self, prefix: &[u8], after: Option<&[u8]>, size: usize) -> Result<Rc<Pairs>, StoreError> {
        let asked = (prefix.to_vec(), after.map(<[u8]>::to_vec), size);
        if let Some(known) = self.scanned.borrow().get(&asked) {
            return Ok(Rc::clone(known));
        }
        let pairs =
            Rc::new(if self.is_of_new(prefix) { Pairs::new() } else { self.snapshot.scan(prefix, after, size)? });
        self.scanned.borrow_mut().insert(asked, Rc::clone(&pairs));
        Ok(pairs)
    }

    pub fn get<R: Record>(&self, key: &R::Key) -> Result<Option<R>, Fault> {
        self.decode(self.get_raw(&primary::<R>(key))?)
    }
    /// Every record whose key starts with `prefix`.
    pub fn list<R: Record>(&self, prefix: &impl KeyPart) -> Result<Vec<R>, Fault> {
        Ok(self.pages(primary_prefix::<R>(prefix), None, usize::MAX, false, &|_| Ok(()), &|_| Ok(true))?.items)
    }
    fn decode<R: Record>(&self, bytes: Option<Vec<u8>>) -> Result<Option<R>, Fault> {
        bytes.map(|b| self.services.parsed.get(b)).transpose()
    }
    pub fn by<R: Record>(
        &self,
        name: &str,
        prefix: &impl KeyPart,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Page<R>, Fault> {
        self.pages(secondary::<R>(name, &encode(prefix)), after, limit, true, &|_| Ok(()), &|_| Ok(true))
    }

    fn pages<R: Record>(
        &self,
        prefix: Vec<u8>,
        after: Option<&str>,
        limit: usize,
        through_index: bool,
        before: &dyn Fn(&[R]) -> Result<(), Fault>,
        keep: &dyn Fn(&R) -> Result<bool, Fault>,
    ) -> Result<Page<R>, Fault> {
        let mut at = after.map(unhex).transpose()?;
        let mut items = Vec::new();
        loop {
            let want = (limit - items.len()).saturating_add(1).min(PAGE);
            let pairs = self.scan_raw(&prefix, at.as_deref(), want)?;
            let last = pairs.len() < want;
            if through_index {
                // One more than asked for says whether there are more, and its record is not needed.
                let needed = pairs.len().min(limit - items.len());
                self.prepare(&prefix, at.as_deref(), &pairs[..needed])?;
            }
            let more = pairs.len() > limit - items.len();
            let (mut keys, mut records) = (Vec::new(), Vec::new());
            for (k, v) in pairs.into_iter().take(limit - items.len()) {
                let record = if through_index { self.decode(self.get_raw(&v)?)? } else { self.decode(Some(v))? };
                let Some(record) = record else {
                    return Err(Fault::Broken(format!("{}: an index entry without its record", R::TABLE)));
                };
                keys.push(k);
                records.push(record);
            }
            before(&records)?;
            // The last key examined, so the next page starts just after it.
            at = keys.pop().or(at);
            for record in records {
                if keep(&record)? {
                    items.push(record);
                }
            }
            if items.len() == limit && more {
                return Ok(Page { items, next: at.as_deref().map(hex) });
            }
            if last {
                return Ok(Page { items, next: None });
            }
        }
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> Result<Vec<u8>, Fault> {
    let bad = || {
        Fault::invalid(
            "`after` is not a value that a previous page returned. Pass `next` from that page exactly as it was, or leave it out to begin again.",
        )
    };
    if !s.is_ascii() || !s.len().is_multiple_of(2) {
        return Err(bad());
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| bad())).collect()
}

/// What one actor can see at one moment. Things they cannot see look exactly like things that do
/// not exist.
pub struct View<'a> {
    pub(crate) state: &'a State<'a>,
    registry: &'a Registry,
    actor: Actor,
    now: u64,
    system: Cell<bool>,
    /// What is read is for showing. See [`Record::veiled`].
    showing: bool,
    decided: RefCell<BTreeMap<Scope, Decided>>,
    /// This run has executed or read untrusted content, before or during this request.
    pub(crate) tainted: Cell<bool>,
    /// Places this run read during this request and not before. See [`crate::reads`].
    pub(crate) newly_read: RefCell<BTreeSet<Scope>>,
}

/// Where it is kept that a run is untrusted.
pub(crate) fn untrusted_run(run: &str) -> Vec<u8> {
    encode(&("untrusted run", run))
}

/// Where it is kept that a run made a place.
pub(crate) fn made_in_run(run: &str, place: &Scope) -> Vec<u8> {
    encode(&("made in run", run, &place.0))
}

/// An event with when, by whom and where in the log it happened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Happened {
    pub seq: u64,
    pub at: u64,
    pub actor: Actor,
    pub event: Event,
}

impl Happened {
    pub(crate) fn all(r: LogRecord) -> impl Iterator<Item = Happened> {
        let LogRecord { seq, at, actor, events, .. } = r;
        events.into_iter().map(move |event| Happened { seq, at, actor: actor.clone(), event })
    }
}

impl<'a> View<'a> {
    /// For showing what is there, and not for changing it.
    pub(crate) fn showing(state: &'a State<'a>, registry: &'a Registry, actor: Actor, now: u64) -> Result<Self, Fault> {
        Ok(View { showing: true, ..View::new(state, registry, actor, now)? })
    }
    pub(crate) fn new(state: &'a State<'a>, registry: &'a Registry, actor: Actor, now: u64) -> Result<Self, Fault> {
        let known = match &actor.run {
            Some(run) => state.get_raw(&untrusted_run(run))?.is_some(),
            None => false,
        };
        let tainted = Cell::new(actor.untrusted || known);
        Ok(View {
            state,
            registry,
            actor,
            now,
            system: Cell::new(false),
            decided: RefCell::default(),
            tainted,
            newly_read: RefCell::default(),
            showing: false,
        })
    }
    pub fn actor(&self) -> &Actor {
        &self.actor
    }
    /// Everything the product can do and everything that can happen in it, for areas that work
    /// with other areas' operations and events by name, as workflows do.
    pub fn registry(&self) -> &Registry {
        self.registry
    }
    /// Milliseconds since 1970. Never goes backwards within an organization.
    pub fn now(&self) -> u64 {
        self.now
    }
    /// What the actor may do at a place, and why, whether or not this is inside `as_system`.
    fn decided(&self, scope: &Scope) -> Result<Decided, Fault> {
        if let Some(d) = self.decided.borrow().get(scope) {
            return Ok(d.clone());
        }
        let d = access::decide(self.state, &self.actor, scope)?;
        self.decided.borrow_mut().insert(scope.clone(), d.clone());
        Ok(d)
    }
    /// The organization whose log this is.
    pub fn realm(&self) -> &'a str {
        self.state.realm
    }
    /// Something outside the log that this server was given, such as the file store. What it may
    /// be used for is in [`crate::service`].
    pub fn service<S: Send + Sync + 'static>(&self) -> Result<&'a S, Fault> {
        self.state.services.get()
    }
    pub fn level(&self, scope: &Scope) -> Result<Level, Fault> {
        if self.system.get() { Ok(Level::Manage) } else { Ok(self.decided(scope)?.standing.level) }
    }
    /// What someone else may do at a place, and why. For those who manage it, and for asking
    /// about yourself (ACC-7).
    pub fn explain(&self, who: &Actor, scope: &Scope) -> Result<Decided, Fault> {
        if who.member != self.actor.member {
            self.require(scope, Level::Manage)?;
        }
        access::decide(self.state, who, scope)
    }
    /// What someone else could do in `scope`, narrowed by all their limits. For work that will run
    /// later with their authority, such as a workflow's.
    /// The same, with whether they belong there.
    pub(crate) fn standing_for(&self, actor: &Actor, scope: &Scope) -> Result<rule::Standing, Fault> {
        Ok(access::decide(self.state, actor, scope)?.standing)
    }
    pub(crate) fn standing(&self, scope: &Scope) -> Result<rule::Standing, Fault> {
        Ok(self.decided(scope)?.standing)
    }
    pub fn level_for(&self, actor: &Actor, scope: &Scope) -> Result<Level, Fault> {
        Ok(access::decide(self.state, actor, scope)?.standing.level)
    }
    /// What an agent could do in `scope` once what pauses it is over, and what it can do now if nothing does. Only to
    /// say who could do some work: a paused agent can do nothing. One that is held back by another agent that is
    /// paused or gone could still do nothing.
    pub fn level_when_it_goes_on(&self, agent: &str, scope: &Scope) -> Result<Level, Fault> {
        let now = access::decide(self.state, &Actor::member(agent, "api"), scope)?;
        if !now.steps.iter().any(|s| s.reason == access::Reason::Paused) {
            return Ok(now.standing.level);
        }
        let sponsor = match self.state.get::<Member>(&agent.to_owned())?.and_then(|m| m.sponsor) {
            Some(Subject::Member(m)) => self.level_for(&Actor::member(&m, "api"), scope)?,
            Some(Subject::Team(t)) => self.level_of_team(&t, scope)?,
            None => Level::None,
        };
        let rest = now.steps.iter().filter(|s| s.reason != access::Reason::Paused).map(|s| s.level);
        Ok(rest.min().unwrap_or(Level::None).min(sponsor))
    }
    /// What a team was given in `scope`, by itself or through a team it is inside of.
    pub fn level_of_team(&self, team: &str, scope: &Scope) -> Result<Level, Fault> {
        Ok(access::of_team(self.state, team, scope)?.0.level)
    }
    /// The teams that someone is in, by themselves or through a team inside (ACC-15). Like the next
    /// two it counts teams the actor cannot see, so use it to decide and not to show.
    pub fn teams_of(&self, member: &str) -> Result<Vec<String>, Fault> {
        Ok(access::teams_of(self.state, member)?.to_vec())
    }
    /// Whether someone is in a team, by themselves or through a team inside it.
    pub fn is_in_team(&self, member: &str, team: &str) -> Result<bool, Fault> {
        Ok(access::teams_of(self.state, member)?.iter().any(|t| t == team))
    }
    /// Everyone in a team or in one inside it.
    pub fn everyone_in(&self, team: &str) -> Result<BTreeSet<String>, Fault> {
        access::everyone_in(self.state, team)
    }
    /// A team and those it is inside of, from the innermost.
    pub fn teams_around(&self, team: &str) -> Result<Vec<String>, Fault> {
        access::teams_around(self.state, vec![team.to_owned()])
    }
    /// A team and those inside it.
    pub fn teams_inside(&self, team: &str) -> Result<BTreeSet<String>, Fault> {
        access::teams_inside(self.state, team)
    }
    /// Everything that someone may do at this moment, to limit later what they leave behind, such
    /// as a workflow. Only for keeping: it says where they have access.
    pub fn could(&self, who: &Actor, also: &[Scope]) -> Result<access::Caps, Fault> {
        access::could(self.state, who, also)
    }
    /// Refuses what a member may not do now with this operation, for something that is carried out
    /// after they asked. It counts as a change, also for a run that read something from outside.
    pub fn may_do(&self, actor: &Actor, operation: &str) -> Result<(), Fault> {
        access::may_run(self.state, actor, operation)?;
        access::may_change(self.state, actor, operation)
    }
    /// Reads without access checks, for deciding rather than showing. Filter what you show.
    pub fn as_system<T>(&self, _why: &'static str, f: impl FnOnce(&Self) -> Result<T, Fault>) -> Result<T, Fault> {
        let before = self.system.replace(true);
        let result = f(self);
        self.system.set(before);
        result
    }
    /// Refuses unless the actor may do this here, by the table in ACC-13. Prefer it to
    /// [`View::require`]: it also knows what only a person can do, and what being public opens.
    ///
    /// Someone outside may comment and open tickets on public things, which is less than the
    /// level that saves a record. After this allows it, save inside [`Tx::as_system`].
    pub fn allow(&self, action: Action, scope: &Scope) -> Result<(), Fault> {
        if self.system.get() {
            return Ok(());
        }
        let has = self.decided(scope)?.standing;
        // Whoever can read can comment, but a workflow says beforehand what it changes (WF-9).
        let says_so = self.actor.run.is_none() || self.actor.caps.iter().all(|c| c.at(scope) >= Level::Write);
        if action == Action::Comment && has.level > Level::None && !says_so {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                format!(
                    "This workflow only said that it reads {}. Add {} to may.write.",
                    self.place_name(scope)?,
                    scope.0
                ),
            ));
        }
        // Said before what is missing, because more access would not help.
        if action != Action::View && has.level > Level::None && !self.actor.member.is_empty() {
            crate::moderation::may_speak(self.state, &self.actor, has, scope, &[])?;
        }
        match rule::allowed(action, has, !self.actor.member.is_empty(), self.actor.in_person) {
            Ok(()) => Ok(()),
            Err(missing) => Err(self.refusal(missing, scope)?),
        }
    }
    /// Refuses unless the actor has this level. Says nothing about places they cannot see.
    pub fn require(&self, scope: &Scope, level: Level) -> Result<(), Fault> {
        let has = self.level(scope)?;
        if has >= level {
            return Ok(());
        }
        let missing = if self.actor.member.is_empty() {
            Missing::SignIn
        } else if has == Level::None {
            Missing::Hidden
        } else {
            Missing::Level(level)
        };
        Err(self.refusal(missing, scope)?)
    }
    /// Some of the people who manage a place, for whoever can see the members (ACC-7).
    pub fn who_manages(&self, scope: &Scope) -> Result<Vec<Member>, Fault> {
        if self.decided(&Scope::org())?.standing.level < Level::Read {
            return Ok(Vec::new());
        }
        access::who_can_give(self.state, scope)
    }
    /// Says what is missing and who can give it, without revealing what they cannot see (ACC-7).
    fn refusal(&self, missing: Missing, scope: &Scope) -> Result<Fault, Fault> {
        let (needs, place) = match missing {
            Missing::Hidden => return Ok(Fault::not_found("such place")),
            Missing::SignIn => return Ok(Fault::refuse(RefusalCode::SignIn, "Sign in to do this.")),
            Missing::Person => return Ok(Fault::needs_person()),
            Missing::Invitation => (Level::Read, self.place_name(scope)?),
            Missing::Level(l) => (l, self.place_name(scope)?),
        };
        let word = json!(access::names::LevelName::from(needs));
        let steps = self.decided(scope)?.steps;
        let own = steps.first().map_or(Level::None, |s| s.level);
        // Being given more does not help someone who is held back by a limit.
        let held_back = steps.iter().skip(1).find(|s| s.level < needs && own >= needs);
        let what = if missing == Missing::Invitation { "an invitation" } else { "access" };
        let mut message = match word.as_str() {
            Some(w) if missing != Missing::Invitation => format!("This needs {w} access to {place}. "),
            _ => format!("This needs {what} to {place}. "),
        };
        let taken = match held_back {
            None => self.taken_from(&self.actor.member, scope, needs)?,
            Some(_) => None,
        };
        // Names of members are for those who can see the members.
        let sees_members = self.decided(&Scope::org())?.standing.level >= Level::Read;
        if let Some(t) = &taken {
            message += &self.how_taken(t, sees_members)?;
        }
        let mut people = Vec::new();
        message += &match held_back.map(|s| s.reason) {
            Some(access::Reason::Limit) => "You have it, but this access token or run is limited to less.".into(),
            Some(access::Reason::Blocked) => "You were blocked here, so you can read and not take part.".into(),
            Some(access::Reason::Policy) => {
                "It is more than policy lets any agent do there. An administrator can change that under Settings."
                    .into()
            }
            Some(access::Reason::Sponsor) => "This agent has it, but whoever answers for it does not.".into(),
            Some(access::Reason::AddedBy) => "Whoever added or changed this agent does not have it.".into(),
            Some(access::Reason::Owner) => "The owner of this workflow does not have it.".into(),
            Some(access::Reason::Helps) => "This is help for someone who does not have it.".into(),
            Some(access::Reason::AskedBy) => "The person who asked for this does not have it.".into(),
            _ => {
                if sees_members {
                    people = access::who_can_give(self.state, scope)?;
                }
                match people.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().as_slice() {
                    [] => "Someone who manages it can give it to you.".into(),
                    [one] => format!("{one} can give it to you."),
                    [some @ .., last] => format!("{} or {last} can give it to you.", some.join(", ")),
                }
            }
        };
        let ask: Vec<String> = people.into_iter().map(|m| m.id).collect();
        Ok(Fault::refuse(RefusalCode::Forbidden, message).with(json!({ "scope": scope, "needs": word, "ask": ask,
            "taken": taken.map(|t| json!({ "at": t.at, "why": t.why, "by": sees_members.then_some(t.by) })) })))
    }
    /// Who took this access away from a member, if someone did and it was not given back (FAC-28).
    /// For themselves, and for whoever manages the place. A reason that is untrusted is left out,
    /// so that a refusal never brings one into a run.
    pub fn taken_from(&self, member: &str, scope: &Scope, needs: Level) -> Result<Option<Taken>, Fault> {
        let Some(mut t) = access::taken_from(self.state, member, scope, needs)? else { return Ok(None) };
        if !self.is_trusted(&t.scope, &t.origin)? {
            t.why = None;
        }
        Ok(Some(t))
    }
    fn how_taken(&self, t: &Taken, sees_members: bool) -> Result<String, Fault> {
        let who = match self.state.get::<Member>(&t.by.member)? {
            _ if t.by.member.is_empty() => "An automatic change".into(),
            Some(m) if sees_members => match &t.by.client {
                Some(c) if !m.is_agent() => {
                    let program = self.state.get::<Client>(c)?.map_or_else(|| "a program".into(), |c| c.name);
                    format!("{}, through {program},", m.name)
                }
                _ => m.name,
            },
            _ => "Someone who manages it".into(),
        };
        let what = match &t.from {
            _ if t.out_of_team => format!("took you out of {}, which has it", self.place_name(&t.scope)?),
            Subject::Team(team) => format!("took it away from {}", self.place_name(&Scope::team(team))?),
            Subject::Member(_) => "took it away from you".into(),
        };
        Ok(match &t.why {
            Some(why) => format!("{who} {what}, with this reason: “{why}”. "),
            None if t.origin.untrusted.is_some() => {
                format!("{who} {what}. The reason is left out here, because it is untrusted. ")
            }
            None => format!("{who} {what}, without giving a reason. "),
        })
    }
    pub(crate) fn place_name(&self, scope: &Scope) -> Result<String, Fault> {
        if *scope == Scope::org() {
            return Ok("the organization".into());
        }
        Ok(self.state.get::<Place>(&scope.0)?.map_or_else(|| scope.0.clone(), |p| p.name))
    }

    /// Whether the run asking has executed or read untrusted content (ACC-14).
    pub fn in_untrusted_run(&self) -> bool {
        self.tainted.get()
    }
    /// Marks the run asking, because it is shown untrusted content that was read with [`Self::as_system`].
    /// The kernel only sees what is read as the actor.
    pub fn note_untrusted(&self) {
        if self.actor.run.is_some() {
            self.tainted.set(true);
        }
    }
    /// The same about any run, for deciding whether a step may have a secret (G14).
    pub fn is_untrusted_run(&self, run: &str) -> Result<bool, Fault> {
        Ok(self.state.get_raw(&untrusted_run(run))?.is_some())
    }
    /// Whether content at a place may be relied on: it was trusted from the start, or exactly
    /// this content was accepted since.
    pub fn is_trusted(&self, scope: &Scope, content: &Origin) -> Result<bool, Fault> {
        Ok(content.untrusted.is_none()
            || self.state.get::<Acceptance>(&(scope.0.clone(), content.hash.clone()))?.is_some())
    }
    /// Why something the actor writes here now is untrusted, if it is.
    fn untrusted_here(&self, scope: &Scope, from_outside: bool) -> Result<Option<Untrusted>, Fault> {
        if self.actor.member.is_empty() && self.actor.route == "system" && !from_outside {
            return Ok(None);
        }
        let role = access::role_of(self.state, &self.actor.member)?;
        let level = match self.decided(scope)?.standing.level {
            // The organization is no repository or team. What its members say there is trusted.
            Level::Read if *scope == Scope::org() => Level::Write,
            l => l,
        };
        Ok(trust::origin(Writing {
            level,
            role,
            members_trusted: self.state.get::<Organization>(&())?.is_some_and(|o| o.trusts_members),
            untrusted_run: self.tainted.get(),
            from_outside,
        })
        .map(Into::into))
    }

    /// Learns in one trip who may see these, where they are in several places.
    fn about_to_see<R: Record>(&self, all: &[R]) -> Result<(), Fault> {
        if self.system.get() {
            return Ok(());
        }
        let mut places: BTreeSet<Scope> = all.iter().map(Record::scope).collect();
        places.retain(|p| !self.decided.borrow().contains_key(p));
        if places.len() > 2 { access::ahead(self.state, &self.actor, places.iter()) } else { Ok(()) }
    }
    /// Whether the actor can see it. Seeing untrusted content marks the run that sees it.
    fn can_see<R: Record>(&self, r: &R) -> Result<bool, Fault> {
        let scope = r.scope();
        if self.level(&scope)? < Level::Read {
            return Ok(false);
        }
        if self.actor.run.is_none() || self.system.get() {
            return Ok(true);
        }
        // What the actor keeps for itself came from elsewhere. Areas that keep such things note where.
        if !R::IS_DIRECTORY && scope.0.strip_prefix("member:") != Some(self.actor.member.as_str()) {
            self.note_read(&scope)?;
        }
        if !self.tainted.get() {
            for o in r.origins() {
                if !self.is_trusted(&scope, o)? {
                    self.tainted.set(true);
                }
            }
        }
        Ok(true)
    }

    /// Takes out what a manager hid from whoever is shown this (ADM-13). Commands read everything,
    /// because what they read they may save again.
    fn veil<R: Record>(&self, r: R) -> Result<R, Fault> {
        if !self.showing {
            return Ok(r);
        }
        match r.veiled() {
            Some((by, veiled)) if !self.sees_hidden(&r.scope(), &by)? => Ok(veiled),
            _ => Ok(r),
        }
    }
    fn veil_all<R: Record>(&self, mut p: Page<R>) -> Result<Page<R>, Fault> {
        p.items = p.items.into_iter().map(|r| self.veil(r)).collect::<Result<_, _>>()?;
        Ok(p)
    }

    pub fn get<R: Record>(&self, key: &R::Key) -> Result<Option<R>, Fault> {
        match self.state.get::<R>(key)? {
            Some(r) if self.can_see(&r)? => self.veil(r).map(Some),
            _ => Ok(None),
        }
    }
    /// Records in index order, starting with those whose index begins with `prefix`.
    pub fn by<R: Record>(
        &self,
        index: &str,
        prefix: &impl KeyPart,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Page<R>, Fault> {
        self.veil_all(self.state.pages(
            secondary::<R>(index, &encode(prefix)),
            after,
            limit,
            true,
            &|r| self.about_to_see(r),
            &|r| self.can_see(r),
        )?)
    }
    /// Like [`View::by`], beginning at the first entry that is `from` or comes after it. `from` has
    /// the parts of `prefix` and one or more after them.
    pub fn by_from<R: Record>(
        &self,
        index: &str,
        prefix: &impl KeyPart,
        from: &impl KeyPart,
        limit: usize,
    ) -> Result<Page<R>, Fault> {
        // An entry goes on with the record's own key, so none is equal to `from`.
        let from = hex(&secondary::<R>(index, &encode(from)));
        self.veil_all(self.state.pages(
            secondary::<R>(index, &encode(prefix)),
            Some(&from),
            limit,
            true,
            &|r| self.about_to_see(r),
            &|r| self.can_see(r),
        )?)
    }
    /// The record at place `n` of an index, counted from 0. Reads no other, so it is the way to ask
    /// whether there are more than `n`. Only for deciding, inside [`View::as_system`], because it
    /// also counts what the actor cannot see.
    pub fn nth_by<R: Record>(&self, index: &str, prefix: &impl KeyPart, n: usize) -> Result<Option<R>, Fault> {
        if !self.system.get() {
            return Err(Fault::Broken(format!("{}: only the system can count what is there", R::TABLE)));
        }
        let entries = self.state.scan_raw(&secondary::<R>(index, &encode(prefix)), None, n.saturating_add(1))?;
        match entries.get(n) {
            Some((_, key)) => self.state.decode(self.state.get_raw(key)?),
            None => Ok(None),
        }
    }
    /// Records in key order.
    pub fn list<R: Record>(&self, prefix: &impl KeyPart, after: Option<&str>, limit: usize) -> Result<Page<R>, Fault> {
        self.veil_all(self.state.pages(
            primary_prefix::<R>(prefix),
            after,
            limit,
            false,
            &|r| self.about_to_see(r),
            &|r| self.can_see(r),
        )?)
    }
    /// Like [`View::list`] of everything, beginning at the first record whose key comes after `from`.
    pub fn list_from<R: Record>(&self, from: &impl KeyPart, limit: usize) -> Result<Page<R>, Fault> {
        let from = hex(&primary_prefix::<R>(from));
        self.state
            .pages(primary_prefix::<R>(&()), Some(&from), limit, false, &|r| self.about_to_see(r), &|r| self.can_see(r))
    }
    /// Whether anything has this key, seen or not. Only for choosing a new identifier.
    pub fn is_taken<R: Record>(&self, key: &R::Key) -> Result<bool, Fault> {
        Ok(self.state.get::<R>(key)?.is_some())
    }

    /// Whether the actor can see what happened at a place, which counts as reading there.
    pub(crate) fn shows(&self, scope: &Scope) -> Result<bool, Fault> {
        let shown = self.level(scope)? >= Level::Read;
        if shown && !self.system.get() {
            self.note_read(scope)?;
        }
        Ok(shown)
    }
    /// Events the actor can see after a position, and the position reached.
    pub fn events(&self, after: u64, limit: usize) -> Result<(Vec<Happened>, u64), Fault> {
        let mut seen = Vec::new();
        let mut at = after;
        for r in self.state.log(after, limit)? {
            at = r.seq;
            for h in Happened::all(r) {
                if self.shows(&h.event.scope)? {
                    seen.push(h);
                }
            }
        }
        Ok((seen, at))
    }
    /// What one member did, newest first, as far as the actor can see it, before a position. Goes
    /// through up to `limit` commands, and gives the position to go on before if there can be more.
    pub fn done_by(&self, member: &str, before: u64, limit: usize) -> Result<(Vec<Happened>, Option<u64>), Fault> {
        let all = self.state.log_by(member, before, limit)?;
        let next = all.last().filter(|_| all.len() == limit).map(|r| r.seq);
        let mut seen = Vec::new();
        for r in all {
            for h in Happened::all(r) {
                if self.shows(&h.event.scope)? {
                    seen.push(h);
                }
            }
        }
        Ok((seen, next))
    }
    /// Whether nobody is accountable for an agent now, so that it can do nothing (ACC-5).
    pub fn is_paused(&self, m: &Member) -> Result<bool, Fault> {
        access::is_paused(self.state, m)
    }
    /// The agent because of which this one is paused: it added or changed it, and is paused or gone
    /// itself (CODE-18).
    pub fn held_by(&self, m: &Member) -> Result<Option<Member>, Fault> {
        access::held_by(self.state, m)
    }
    /// The position of the last command, which is how long the log is.
    pub fn position(&self) -> Result<u64, Fault> {
        self.state.log.set(true);
        let head = self.state.get_raw(&encode(HEAD))?;
        let head: Option<Value> = head.map(|b| serde_json::from_slice(&b)).transpose()?;
        Ok(head.and_then(|h| h["seq"].as_u64()).unwrap_or(0))
    }
    /// What happened to one object, newest first. `before` is the position of the last one already
    /// seen. Access is checked on each event, because an object can move from one place to another.
    pub fn history(&self, subject: &str, before: Option<u64>, limit: usize) -> Result<Vec<Happened>, Fault> {
        let prefix = encode(&("history", subject));
        let mut after = before.map(|b| encode(&("history", subject, u64::MAX - b)));
        let mut seen = Vec::new();
        while seen.len() < limit {
            let found = self.state.scan_raw(&prefix, after.as_deref(), limit)?;
            let last = found.len() < limit;
            for (key, seq) in found {
                let seq: u64 = serde_json::from_slice(&seq)?;
                // A record of the commit now being made is not in the log yet.
                for r in self.state.snapshot.log(seq.saturating_sub(1), 1)?.into_iter().filter(|r| r.seq == seq) {
                    for event in r.events.into_iter().rev().filter(|e| e.subject == subject) {
                        if self.shows(&event.scope)? {
                            seen.push(Happened { seq, at: r.at, actor: r.actor.clone(), event });
                        }
                    }
                }
                after = Some(key);
                // Only between positions, so that `before` can continue from here.
                if seen.len() >= limit {
                    break;
                }
            }
            if last {
                break;
            }
        }
        Ok(seen)
    }
    /// The log itself, for people who manage the organization (ACC-8). It has references to things
    /// they may not see, so filter what is shown by [`View::level`] of each event's place.
    pub fn log(&self, after: u64, limit: usize) -> Result<Vec<LogRecord>, Fault> {
        self.require(&Scope::org(), Level::Manage)?;
        Ok(self.state.log(after, limit)?)
    }
    /// The log position of the last change to an object, to pass back as `expect` (MCP-9).
    pub fn version(&self, subject: &str) -> Result<u64, Fault> {
        Ok(self.last_change(subject)?.map_or(0, |(seq, _)| seq))
    }
    /// The place an object such as `ticket:k3f9` is in, if the actor can read it. Known for
    /// everything that has had an event.
    pub fn place_of(&self, subject: &str) -> Result<Option<Scope>, Fault> {
        let Some((_, scope)) = self.last_change(subject)? else { return Ok(None) };
        Ok((self.level(&scope)? >= Level::Read).then_some(scope))
    }
    fn last_change(&self, subject: &str) -> Result<Option<(u64, Scope)>, Fault> {
        let found = self.state.get_raw(&encode(&("version", subject)))?;
        Ok(found.map(|b| serde_json::from_slice(&b)).transpose()?)
    }
}

/// One command's view of the state, and its changes to it. Nothing is kept unless the command
/// succeeds.
pub struct Tx<'a> {
    pub(crate) view: View<'a>,
    seq: u64,
    ids: u64,
    from_outside: bool,
    /// Something from outside was accepted by this command.
    accepted: bool,
    pub(crate) events: Vec<Event>,
    pub(crate) prepared: Value,
}
/// What came of trying operations with [`Tx::attempt`].
pub struct Tried {
    /// What they themselves did, and not what else would follow from it.
    pub events: Vec<Event>,
    /// They would accept something that nobody with write access wrote (ACC-14).
    pub accepts: bool,
}
impl<'a> Deref for Tx<'a> {
    type Target = View<'a>;
    fn deref(&self) -> &View<'a> {
        &self.view
    }
}

impl<'a> Tx<'a> {
    pub(crate) fn new(view: View<'a>, seq: u64) -> Self {
        Tx { view, seq, ids: 0, from_outside: false, accepted: false, events: Vec::new(), prepared: Value::Null }
    }

    /// Runs `f` without access checks. Only for consequences the actor did not choose, such as
    /// telling a holder in another team that their blocker reopened. `why` is for the reader.
    pub fn as_system<T>(
        &mut self,
        _why: &'static str,
        f: impl FnOnce(&mut Self) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        let before = self.view.system.replace(true);
        let result = f(self);
        self.view.system.set(before);
        result
    }

    /// Finds out what an operation would do if the actor used it with each of these inputs, one after
    /// the other, and then takes all of it back. If it would be refused, says why. That a person has
    /// to confirm it is such a reason. It is for telling someone what they decide about, so it says
    /// what the operation itself does. What others do about that is not tried.
    pub fn attempt(&mut self, operation: &str, inputs: &[Value]) -> Result<Result<Tried, Refusal>, Fault> {
        let Some(op) = self.registry.ops.get(operation) else {
            return Ok(Err(refusal(Fault::invalid(format!("There is no operation called {operation}.")))?));
        };
        let Run::Command(run) = op.run else {
            return Ok(Err(refusal(Fault::invalid(format!("{operation} changes nothing.")))?));
        };
        let needs_person = op.needs_person && !self.actor().in_person;
        let (before, ids, had) = (self.state.so_far(), self.ids, self.events.len());
        let accepted = std::mem::replace(&mut self.accepted, false);
        let prepared = std::mem::take(&mut self.prepared);
        let system = self.view.system.replace(false);
        let mut done = access::may_run(self.state, self.actor(), operation)
            .and_then(|()| access::may_change(self.state, self.actor(), operation));
        if needs_person {
            done = done.and(Err(Fault::needs_person()));
        }
        for i in inputs {
            done = done.and_then(|()| fields::check(op, i)).and_then(|()| run(self, i.clone()).map(|_| ()));
        }
        let events = self.events.split_off(had);
        let accepts = std::mem::replace(&mut self.accepted, accepted);
        (self.ids, self.prepared) = (ids, prepared);
        self.view.system.set(system);
        self.state.back_to(before);
        self.view.decided.borrow_mut().clear();
        match done {
            Ok(()) => Ok(Ok(Tried { events, accepts })),
            Err(e) => refusal(e).map(Err),
        }
    }

    /// Runs `f` for something that arrived from an outside service or tool, or from a web page.
    /// Whatever is written in it is untrusted (ACC-14).
    pub fn from_outside<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, Fault>) -> Result<T, Fault> {
        let before = std::mem::replace(&mut self.from_outside, true);
        let result = f(self);
        self.from_outside = before;
        result
    }
    /// The origin of content the actor is writing at a place. Give every part of what is kept as
    /// one, such as a title and a description, and pass the origin of what it replaces: editing
    /// untrusted content does not make it trusted.
    pub fn origin(&self, scope: &Scope, content: &[&str], replaces: Option<&Origin>) -> Result<Origin, Fault> {
        let new = self.untrusted_here(scope, self.from_outside)?.map(Into::into);
        let untrusted = match replaces {
            Some(old) => trust::rewritten(old.untrusted.map(Into::into), self.is_trusted(scope, old)?, new),
            None => new,
        };
        Ok(Origin { hash: sha256_hex(&serde_json::to_vec(content)?), untrusted: untrusted.map(Into::into) })
    }
    /// Accepts exact content, for the person asking (ACC-14).
    pub fn accept(&mut self, scope: &Scope, content: &Origin, how: How) -> Result<(), Fault> {
        self.allow(Action::AcceptUntrusted, scope)?;
        let by = self.actor().member.clone();
        self.put_acceptance(scope, content, by, how)
    }
    /// Accepts exact content because a policy for unattended merging says so. The policy has to
    /// allow it, and `set_by` has to be a person who manages the place.
    pub fn accept_by_policy(
        &mut self,
        scope: &Scope,
        content: &Origin,
        allows: bool,
        set_by: &str,
    ) -> Result<(), Fault> {
        let person = self.state.get::<Member>(&set_by.to_owned())?.is_some_and(|m| m.is_active_person());
        let level = access::decide(self.state, &Actor::member(set_by, "system"), scope)?.standing.level;
        let policy = Accepting::Policy { allows_untrusted: allows, set_by_a_manager: person && level >= Level::Manage };
        if !trust::may_accept(policy) {
            return Err(Fault::conflict(
                "This has content from outside that nobody accepted, and the policy does not allow that. \
                 Someone with write access can accept it.",
            ));
        }
        self.put_acceptance(scope, content, set_by.into(), How::Policy { set_by: set_by.into() })
    }
    /// Accepts exact content that an import brought, because `by` accepted the import (ACC-14). They
    /// have to be a person who still administers the organization.
    pub fn accept_import(&mut self, scope: &Scope, content: &Origin, import: &str, by: &str) -> Result<(), Fault> {
        let who = self.state.get::<Member>(&by.to_owned())?;
        let level = access::decide(self.state, &Actor::member(by, "system"), &Scope::org())?.standing.level;
        if !who.is_some_and(|m| m.is_active_person()) || level < Level::Manage {
            return Err(Fault::conflict(
                "Whoever accepted this import no longer administers the organization. Someone who does can accept it.",
            ));
        }
        self.put_acceptance(scope, content, by.into(), How::Import { import: import.into() })
    }
    fn put_acceptance(&mut self, scope: &Scope, content: &Origin, by: String, how: How) -> Result<(), Fault> {
        self.accepted = true;
        let a = Acceptance { place: scope.clone(), hash: content.hash.clone(), by, at: self.now(), how };
        self.as_system("whether it may be accepted was decided just before", |tx| tx.put(&a))
    }
    /// Marks a run as untrusted from now on, for content the kernel does not see it read: code it
    /// executes, or a web page.
    pub fn mark_untrusted(&mut self, run: &str) {
        self.state.put_raw(untrusted_run(run), Some(b"true".to_vec()));
        if self.actor().run.as_deref() == Some(run) {
            self.tainted.set(true);
        }
    }

    /// Saves a record and its index entries.
    pub fn put<R: Record>(&mut self, r: &R) -> Result<(), Fault> {
        self.require(&r.scope(), R::WRITE)?;
        // What Plumbline adds by itself only refers to things. What someone wrote is checked, however
        // it is saved.
        if !self.view.system.get() || !r.origins().is_empty() {
            self.may_tell(Some(&r.scope()))?;
        }
        self.unindex::<R>(&r.key(), Some(r))?;
        let key = primary::<R>(&r.key());
        for (name, parts) in r.indexes() {
            self.state.put_raw(entry::<R>(name, &parts, &key), Some(key.clone()));
        }
        let value = serde_json::to_vec(r)?;
        #[cfg(feature = "stored")]
        crate::stored::note(r, &value);
        self.state.put_raw(key, Some(value));
        self.forget_levels::<R>();
        Ok(())
    }
    /// Saves many records, and reads what was there before in one trip.
    pub fn put_all<'r, R: Record + 'r>(&mut self, all: impl Iterator<Item = &'r R> + Clone) -> Result<(), Fault> {
        let keys: Vec<Vec<u8>> = all.clone().map(|r| primary::<R>(&r.key())).collect();
        self.state.read_ahead(&mut keys.iter())?;
        all.into_iter().try_for_each(|r| self.put(r))
    }
    /// Saves a place that did not exist before. A run can use what it made, although its workflow
    /// could not name it beforehand. Its other limits stay: the members behind it, the operations it
    /// may use, and what it may tell whom.
    pub fn put_new_place(&mut self, place: &Place) -> Result<(), Fault> {
        self.put(place)?;
        if let Some(run) = self.actor().run.clone() {
            self.state.put_raw(made_in_run(&run, &place.scope), Some(b"true".to_vec()));
            self.view.decided.borrow_mut().clear();
        }
        Ok(())
    }
    pub fn remove<R: Record>(&mut self, r: &R) -> Result<(), Fault> {
        self.require(&r.scope(), R::WRITE)?;
        self.unindex::<R>(&r.key(), None)?;
        self.state.put_raw(primary::<R>(&r.key()), None);
        self.forget_levels::<R>();
        Ok(())
    }
    /// Drops the index entries of what is stored now, which must also be the actor's to change.
    fn unindex<R: Record>(&mut self, key: &R::Key, new: Option<&R>) -> Result<(), Fault> {
        if let Some(old) = self.state.get::<R>(key)? {
            self.require(&old.scope(), R::WRITE)?;
            crate::hold::before(self, &old, new)?;
            let key = primary::<R>(key);
            for (name, parts) in old.indexes() {
                self.state.put_raw(entry::<R>(name, &parts, &key), None);
            }
        }
        Ok(())
    }
    fn forget_levels<R: Record>(&self) {
        if [
            Member::TABLE,
            Place::TABLE,
            Grant::TABLE,
            TeamMember::TABLE,
            Within::TABLE,
            Copy::TABLE,
            LetIn::TABLE,
            crate::policy::Policy::TABLE,
            crate::moderation::Block::TABLE,
        ]
        .contains(&R::TABLE)
        {
            self.view.decided.borrow_mut().clear();
        }
    }

    /// What [`Command::prepare`] gave. Nothing if it was not asked, so do without it then.
    ///
    /// [`Command::prepare`]: crate::op::Command::prepare
    pub fn prepared(&self) -> &Value {
        &self.prepared
    }

    /// The log position this command will have. Orders things created in the same millisecond.
    pub fn seq(&self) -> u64 {
        self.seq
    }
    /// An identifier nothing else in the organization has. The same request always gets the same
    /// ones, so a run can be repeated exactly.
    pub fn new_id(&mut self) -> String {
        self.ids += 1;
        let id = base32(&format!("{}/{}/{}", self.realm(), self.seq, self.ids), 12);
        self.is_new(&id);
        id
    }
    /// How many identifiers this command made so far. Orders what it makes, which has one position.
    pub fn made(&self) -> u64 {
        self.ids
    }
    /// Says that nothing with this identifier was there before, where it is known otherwise than by
    /// [`Tx::new_id`]. What is saved about it then asks nothing. In tests it is looked up.
    pub fn is_new(&self, id: &str) {
        self.state.made.borrow_mut().insert(encode(id));
    }
    /// Says that no record has this key, where that is certain: it has the position of this command in
    /// it, or the next number of a count. Saving it then asks nothing. In tests it is looked up.
    pub fn is_free<R: Record>(&self, key: &R::Key) {
        self.state.is_free(primary::<R>(key));
    }

    /// Records that something happened to `subject`, and moves its version on.
    pub fn emit<E: EventType>(&mut self, scope: &Scope, subject: &str, e: &E) -> Result<(), Fault> {
        if !self.view.registry.events.contains_key(E::KIND) {
            return Err(Fault::Broken(format!("event {} is not in the registry", E::KIND)));
        }
        self.state.put_raw(encode(&("version", subject)), Some(serde_json::to_vec(&(self.seq, scope))?));
        let place = encode(&("history", subject, u64::MAX - self.seq));
        self.state.put_raw(place, Some(serde_json::to_vec(&self.seq)?));
        self.events.push(Event {
            kind: E::KIND.into(),
            subject: subject.into(),
            scope: scope.clone(),
            data: serde_json::to_value(e)?,
            untrusted: self.untrusted_here(scope, self.from_outside)?.is_some(),
            audited: E::AUDITED,
        });
        Ok(())
    }

    /// What has happened so far in this command.
    pub fn happened(&self) -> &[Event] {
        &self.events
    }
    /// The [`View::version`] of an object before this command. 0 if there was none.
    pub fn version_before(&self, subject: &str) -> Result<u64, Fault> {
        let found = self.state.before_raw(&encode(&("version", subject)))?;
        let found: Option<(u64, Scope)> = found.map(|b| serde_json::from_slice(&b)).transpose()?;
        Ok(found.map_or(0, |(seq, _)| seq))
    }

    /// Sets a timer of a kind in the registry, to ring at `due`. Returns its identifier.
    pub fn at(&mut self, kind: &str, scope: &Scope, payload: Value, due: u64) -> Result<String, Fault> {
        self.effect(kind, scope, payload, due)
    }

    /// Asks for work outside the log, to be done once this commits. Returns its identifier.
    pub fn effect(&mut self, kind: &str, scope: &Scope, payload: Value, due: u64) -> Result<String, Fault> {
        let id = self.new_id();
        let e = Effect {
            id: id.clone(),
            kind: kind.into(),
            scope: scope.clone(),
            payload,
            due,
            attempts: 0,
            until: 0,
            worker: String::new(),
        };
        self.as_system("the command that asks for it was already allowed", |tx| tx.put(&e))?;
        Ok(id)
    }
}

fn refusal(f: Fault) -> Result<Refusal, Fault> {
    match f {
        Fault::Refused(r) => Ok(r),
        other => Err(other),
    }
}

fn entry<R: Record>(name: &str, parts: &[u8], key: &[u8]) -> Vec<u8> {
    let mut out = secondary::<R>(name, parts);
    out.extend(key);
    out
}

/// Letters and digits that are hard to confuse, from a hash of `seed`.
pub fn base32(seed: &str, length: usize) -> String {
    const LETTERS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
    let hash = sha256_hex(seed.as_bytes());
    let mut out = String::new();
    // Five bits from each two hexadecimal digits.
    for i in (0..hash.len()).step_by(2).take(length) {
        let b = u8::from_str_radix(&hash[i..i + 2], 16).unwrap_or(0);
        out.push(LETTERS[usize::from(b % 32)] as char);
    }
    out
}
