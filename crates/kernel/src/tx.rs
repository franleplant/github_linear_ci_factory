//! How areas read and change state. Access is checked here, on every record, and nowhere else.

use crate::access::{self, Actor, Grant, Member, Place, Scope, TeamMember};
use crate::event::{Event, EventType};
use crate::key::{KeyPart, encode};
use crate::log::{LogRecord, sha256_hex};
use crate::op::{Fault, RefusalCode, Registry};
use crate::outbox::Effect;
use crate::record::{Record, primary, primary_prefix, secondary};
use crate::service::Services;
use crate::store::{Pairs, Snapshot, StoreError};
use rules::access::Level;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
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
    snapshot: &'a dyn Snapshot,
    services: &'a Services,
    accepted: RefCell<Layer>,
    pending: RefCell<Layer>,
    read: RefCell<BTreeMap<Vec<u8>, Option<Vec<u8>>>>,
    /// Scans already made. The snapshot does not change, so commands
    /// that share a commit share these too.
    scanned: RefCell<BTreeMap<Asked, Rc<Pairs>>>,
}
/// A scan's prefix, start and limit.
type Asked = (Vec<u8>, Option<Vec<u8>>, usize);

/// Scans ask for a multiple of this many, so that nearly equal ones can be shared.
const BLOCK: usize = 64;

const PAGE: usize = 256;

impl<'a> State<'a> {
    pub fn new(snapshot: &'a dyn Snapshot, services: &'a Services) -> Self {
        State {
            snapshot,
            services,
            accepted: RefCell::default(),
            pending: RefCell::default(),
            read: RefCell::default(),
            scanned: RefCell::default(),
        }
    }
    pub fn accept(&self) {
        self.accepted.borrow_mut().append(&mut self.pending.borrow_mut());
    }
    pub fn discard(&self) {
        self.pending.borrow_mut().clear();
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
        let found = self.snapshot.get(key)?;
        self.read.borrow_mut().insert(key.to_vec(), found.clone());
        Ok(found)
    }
    pub fn put_raw(&self, key: Vec<u8>, value: Option<Vec<u8>>) {
        self.pending.borrow_mut().insert(key, value);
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
    /// Stored pairs, shared by all the commands of one commit.
    fn block(&self, prefix: &[u8], after: Option<&[u8]>, size: usize) -> Result<Rc<Pairs>, StoreError> {
        let asked = (prefix.to_vec(), after.map(<[u8]>::to_vec), size);
        if let Some(known) = self.scanned.borrow().get(&asked) {
            return Ok(Rc::clone(known));
        }
        let pairs = Rc::new(self.snapshot.scan(prefix, after, size)?);
        self.scanned.borrow_mut().insert(asked, Rc::clone(&pairs));
        Ok(pairs)
    }

    pub fn get<R: Record>(&self, key: &R::Key) -> Result<Option<R>, Fault> {
        self.decode(self.get_raw(&primary::<R>(key))?)
    }
    fn decode<R: Record>(&self, bytes: Option<Vec<u8>>) -> Result<Option<R>, Fault> {
        bytes.map(|b| serde_json::from_slice(&b)).transpose().map_err(|e| Fault::Broken(format!("{}: {e}", R::TABLE)))
    }
    pub fn by<R: Record>(
        &self,
        name: &str,
        prefix: &impl KeyPart,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Page<R>, Fault> {
        self.pages(secondary::<R>(name, &encode(prefix)), after, limit, true, &|_| Ok(true))
    }

    fn pages<R: Record>(
        &self,
        prefix: Vec<u8>,
        after: Option<&str>,
        limit: usize,
        through_index: bool,
        keep: &dyn Fn(&R) -> Result<bool, Fault>,
    ) -> Result<Page<R>, Fault> {
        let mut at = after.map(unhex).transpose()?;
        let mut items = Vec::new();
        loop {
            let want = (limit - items.len()).saturating_add(1).min(PAGE);
            let pairs = self.scan_raw(&prefix, at.as_deref(), want)?;
            let last = pairs.len() < want;
            for (k, v) in pairs {
                if items.len() == limit {
                    // `at` is the last key examined, so the next page starts just after it.
                    return Ok(Page { items, next: at.as_deref().map(hex) });
                }
                let record = if through_index { self.decode(self.get_raw(&v)?)? } else { self.decode(Some(v))? };
                let Some(record) = record else {
                    return Err(Fault::Broken(format!("{}: an index entry without its record", R::TABLE)));
                };
                if keep(&record)? {
                    items.push(record);
                }
                at = Some(k);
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
    let bad = || Fault::invalid("`after` is not a value that a previous page returned.");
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
    levels: RefCell<BTreeMap<Scope, Level>>,
}

/// An event with when, by whom and where in the log it happened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Happened {
    pub seq: u64,
    pub at: u64,
    pub actor: Actor,
    pub event: Event,
}

impl<'a> View<'a> {
    pub(crate) fn new(state: &'a State<'a>, registry: &'a Registry, actor: Actor, now: u64) -> Self {
        View { state, registry, actor, now, system: Cell::new(false), levels: RefCell::default() }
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
    /// Something outside the log that this server was given, such as the file store. What it may
    /// be used for is in [`crate::service`].
    pub fn service<S: Send + Sync + 'static>(&self) -> Result<&'a S, Fault> {
        self.state.services.get()
    }
    pub fn level(&self, scope: &Scope) -> Result<Level, Fault> {
        if self.system.get() {
            return Ok(Level::Manage);
        }
        if let Some(l) = self.levels.borrow().get(scope) {
            return Ok(*l);
        }
        let l = access::level(self.state, &self.actor, scope)?;
        self.levels.borrow_mut().insert(scope.clone(), l);
        Ok(l)
    }
    /// What someone else could do in `scope`, narrowed by all their limits. For work that will run
    /// later with their authority, such as a workflow's.
    pub fn level_for(&self, actor: &Actor, scope: &Scope) -> Result<Level, Fault> {
        access::level(self.state, actor, scope)
    }
    /// Reads without access checks, for deciding rather than showing. Filter what you show.
    pub fn as_system<T>(&self, _why: &'static str, f: impl FnOnce(&Self) -> Result<T, Fault>) -> Result<T, Fault> {
        let before = self.system.replace(true);
        let result = f(self);
        self.system.set(before);
        result
    }
    /// Refuses unless the actor has this level. Says nothing about places they cannot see.
    pub fn require(&self, scope: &Scope, level: Level) -> Result<(), Fault> {
        let has = self.level(scope)?;
        if has >= level {
            Ok(())
        } else if self.actor.member.is_empty() {
            Err(Fault::refuse(RefusalCode::SignIn, "Sign in to do this."))
        } else if has == Level::None {
            Err(Fault::not_found("such place"))
        } else {
            let needs = access::names::LevelName::from(level);
            let need = json!(needs);
            let need = need.as_str().unwrap_or_default();
            Err(Fault::refuse(
                RefusalCode::Forbidden,
                format!("This needs {need} access to {}. Someone who manages it can give it to you.", scope.0),
            )
            .with(json!({ "scope": scope, "needs": needs })))
        }
    }
    fn can_see<R: Record>(&self, r: &R) -> Result<bool, Fault> {
        Ok(self.level(&r.scope())? >= Level::Read)
    }

    pub fn get<R: Record>(&self, key: &R::Key) -> Result<Option<R>, Fault> {
        match self.state.get::<R>(key)? {
            Some(r) if self.can_see(&r)? => Ok(Some(r)),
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
        self.state.pages(secondary::<R>(index, &encode(prefix)), after, limit, true, &|r| self.can_see(r))
    }
    /// Records in key order.
    pub fn list<R: Record>(&self, prefix: &impl KeyPart, after: Option<&str>, limit: usize) -> Result<Page<R>, Fault> {
        self.state.pages(primary_prefix::<R>(prefix), after, limit, false, &|r| self.can_see(r))
    }
    /// Whether anything has this key, seen or not. Only for choosing a new identifier.
    pub fn is_taken<R: Record>(&self, key: &R::Key) -> Result<bool, Fault> {
        Ok(self.state.get::<R>(key)?.is_some())
    }

    /// Events the actor can see after a position, and the position reached.
    pub fn events(&self, after: u64, limit: usize) -> Result<(Vec<Happened>, u64), Fault> {
        let mut seen = Vec::new();
        let mut at = after;
        for r in self.state.snapshot.log(after, limit)? {
            at = r.seq;
            for event in r.events {
                if self.level(&event.scope)? >= Level::Read {
                    seen.push(Happened { seq: r.seq, at: r.at, actor: r.actor.clone(), event });
                }
            }
        }
        Ok((seen, at))
    }
    /// The last position in the log. Following from here misses nothing.
    pub fn end(&self) -> Result<u64, Fault> {
        Ok(crate::engine::head(self.state)?.seq)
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
                    for event in r.events.into_iter().filter(|e| e.subject == subject) {
                        if self.level(&event.scope)? >= Level::Read {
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
    /// The log itself, for people who manage the organization (ACC-8).
    pub fn log(&self, after: u64, limit: usize) -> Result<Vec<LogRecord>, Fault> {
        self.require(&Scope::org(), Level::Manage)?;
        Ok(self.state.snapshot.log(after, limit)?)
    }
    /// The log position of the last change to an object, to pass back as `expect` (MCP-9).
    pub fn version(&self, subject: &str) -> Result<u64, Fault> {
        let found = self.state.get_raw(&encode(&("version", subject)))?;
        Ok(found.map(|b| serde_json::from_slice(&b)).transpose()?.unwrap_or(0))
    }
}

/// One command's view of the state, and its changes to it. Nothing is kept unless the command
/// succeeds.
pub struct Tx<'a> {
    view: View<'a>,
    realm: String,
    seq: u64,
    ids: u64,
    pub(crate) events: Vec<Event>,
}
impl<'a> Deref for Tx<'a> {
    type Target = View<'a>;
    fn deref(&self) -> &View<'a> {
        &self.view
    }
}

impl<'a> Tx<'a> {
    pub(crate) fn new(view: View<'a>, realm: &str, seq: u64) -> Self {
        Tx { view, realm: realm.to_owned(), seq, ids: 0, events: Vec::new() }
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

    /// Saves a record and its index entries.
    pub fn put<R: Record>(&mut self, r: &R) -> Result<(), Fault> {
        self.require(&r.scope(), R::WRITE)?;
        self.unindex::<R>(&r.key())?;
        let key = primary::<R>(&r.key());
        for (name, parts) in r.indexes() {
            self.state.put_raw(entry::<R>(name, &parts, &key), Some(key.clone()));
        }
        self.state.put_raw(key, Some(serde_json::to_vec(r)?));
        self.forget_levels::<R>();
        Ok(())
    }
    pub fn remove<R: Record>(&mut self, r: &R) -> Result<(), Fault> {
        self.require(&r.scope(), R::WRITE)?;
        self.unindex::<R>(&r.key())?;
        self.state.put_raw(primary::<R>(&r.key()), None);
        self.forget_levels::<R>();
        Ok(())
    }
    /// Drops the index entries of what is stored now, which must also be the actor's to change.
    fn unindex<R: Record>(&mut self, key: &R::Key) -> Result<(), Fault> {
        if let Some(old) = self.state.get::<R>(key)? {
            self.require(&old.scope(), R::WRITE)?;
            let key = primary::<R>(key);
            for (name, parts) in old.indexes() {
                self.state.put_raw(entry::<R>(name, &parts, &key), None);
            }
        }
        Ok(())
    }
    fn forget_levels<R: Record>(&self) {
        if [Member::TABLE, Place::TABLE, Grant::TABLE, TeamMember::TABLE].contains(&R::TABLE) {
            self.view.levels.borrow_mut().clear();
        }
    }

    /// The log position this command will have. Orders things created in the same millisecond.
    pub fn seq(&self) -> u64 {
        self.seq
    }
    /// An identifier nothing else in the organization has. The same request always gets the same
    /// ones, so a run can be repeated exactly.
    pub fn new_id(&mut self) -> String {
        self.ids += 1;
        base32(&format!("{}/{}/{}", self.realm, self.seq, self.ids), 12)
    }

    /// Records that something happened to `subject`, and moves its version on.
    pub fn emit<E: EventType>(&mut self, scope: &Scope, subject: &str, e: &E) -> Result<(), Fault> {
        if !self.view.registry.events.contains_key(E::KIND) {
            return Err(Fault::Broken(format!("event {} is not in the registry", E::KIND)));
        }
        self.state.put_raw(encode(&("version", subject)), Some(serde_json::to_vec(&self.seq)?));
        let place = encode(&("history", subject, u64::MAX - self.seq));
        self.state.put_raw(place, Some(serde_json::to_vec(&self.seq)?));
        self.events.push(Event {
            kind: E::KIND.into(),
            subject: subject.into(),
            scope: scope.clone(),
            data: serde_json::to_value(e)?,
            untrusted: self.actor().untrusted,
        });
        Ok(())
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
