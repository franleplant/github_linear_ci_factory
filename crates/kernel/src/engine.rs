//! Runs operations against a store.

use crate::access::{self, Actor, Here, Scope, Token};
use crate::closing;
use crate::event::Event;
use crate::fields;
use crate::key::encode;
use crate::log::{LogRecord, sha256_hex};
use crate::lookout::{Looked, Lookout};
use crate::op::{Fault, OpInfo, Prepare, RefusalCode, Registry, Run};
use crate::outbox::{self, Effect};
use crate::service::Services;
use crate::store::{Commit, Store, StoreError};
use crate::tx::{HEAD, Happened, State, Tx, View};
use crate::watch::{self, Footprint};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Debug)]
pub struct Request {
    pub actor: Actor,
    pub op: String,
    pub input: Value,
    /// Repeating a request with the same key returns the first answer and changes nothing (MCP-9).
    pub key: Option<String>,
    /// Refuse if this object has changed since this position (MCP-9, QUAL-10).
    pub expect: Option<(String, u64)>,
    /// Say what would happen, and change nothing (MCP-10, WF-7).
    pub preview: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    /// The log position this answer is about. Following from here misses nothing (CHAT-16).
    pub seq: u64,
    pub output: Value,
    pub events: Vec<Event>,
    /// This request was already carried out, and this is what it answered then.
    pub repeated: bool,
}

/// Where the log ends. Kept with the state, so it moves in the same commit.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Head {
    seq: u64,
    hash: String,
    /// The latest time any command ran at, so time never goes backwards.
    clock: u64,
    #[serde(skip)]
    realm: String,
}

#[derive(Serialize, Deserialize)]
struct Done {
    seq: u64,
    asked: String,
    output: Value,
    events: Vec<Event>,
}

/// What [`Engine::answer`] found.
#[derive(Clone, Debug)]
pub struct Answered {
    pub output: Value,
    /// The log position it is about.
    pub seq: u64,
    /// The version of the state it is about, for [`Engine::written`].
    pub version: u64,
    pub from: Footprint,
}

/// What [`Engine::written`] found.
#[derive(Clone, Debug, Default)]
pub struct Written {
    /// The version of the state now.
    pub version: u64,
    /// The position of its newest event.
    pub seq: u64,
    /// Nothing if it was too long ago to tell.
    pub keys: Option<Vec<Vec<u8>>>,
}

/// Someone who follows what happens, for [`Engine::tell`].
#[derive(Clone, Debug)]
pub struct Listener {
    pub actor: Actor,
    /// The last position they know of.
    pub after: u64,
    /// The newest event that they can see is enough, because it is only a sign to look again.
    pub only_newest: bool,
}

/// What [`Engine::tell`] found.
#[derive(Clone, Debug)]
pub struct Told {
    pub happened: Vec<Happened>,
    /// For each of those who asked, the numbers of what they can see in `happened`.
    pub shown: Vec<Vec<usize>>,
    /// The position reached.
    pub at: u64,
    /// There may be more after it.
    pub more: bool,
    /// Someone's membership, token or access may have changed.
    pub access_changed: bool,
}

/// How many commands may share one commit.
const BATCH: usize = 256;
/// How far reactions may set off further reactions.
const DEPTH: usize = 8;

type Answer = Result<Reply, Fault>;
type Work = Box<dyn FnOnce(&Engine, &State, &mut Head, &mut Vec<LogRecord>) -> Answer + Send>;

/// What someone waiting in line is told.
enum Turn {
    Answer(Answer),
    /// Nobody is working any more, so do the work for everyone waiting, yourself included.
    Lead,
}
type Job = (Sender<Turn>, Work);

/// Commands to one organization, waiting for their turn.
#[derive(Default)]
struct Line {
    waiting: VecDeque<Job>,
    /// Someone is working, or has been told to.
    busy: bool,
}

pub struct Engine {
    registry: Registry,
    pub(crate) store: Arc<dyn Store>,
    pub(crate) lookout: Lookout,
    services: Services,
    lines: Mutex<BTreeMap<String, Arc<Mutex<Line>>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
fn head(state: &State) -> Result<Head, Fault> {
    Ok(state.get_raw(&encode(HEAD))?.map(|b| serde_json::from_slice(&b)).transpose()?.unwrap_or_default())
}

/// What a run learned from one request that it had not before.
#[derive(Clone, Default)]
struct Learned {
    /// It read untrusted content.
    untrusted: bool,
    /// It read something at these places.
    places: BTreeSet<Scope>,
}
impl Learned {
    fn from(v: &View, was_untrusted: bool) -> Self {
        Learned { untrusted: v.in_untrusted_run() && !was_untrusted, places: v.newly_read.borrow().clone() }
    }
    fn keep(&self, tx: &mut Tx, run: &str) -> Result<(), Fault> {
        if self.untrusted {
            tx.mark_untrusted(run);
        }
        self.places.iter().try_for_each(|p| tx.has_read(run, p))
    }
    fn is_nothing(&self) -> bool {
        !self.untrusted && self.places.is_empty()
    }
}
/// Told to whoever asked, also when nothing is committed.
type Noted = Arc<Mutex<Learned>>;

/// Runs `f`, and notes what the run asking learned from it, in the same commit as what it did with
/// it.
fn noticing(tx: &mut Tx, told: &Noted, f: impl FnOnce(&mut Tx) -> Result<Value, Fault>) -> Result<Value, Fault> {
    let before = tx.in_untrusted_run();
    let output = f(tx);
    if let Some(run) = tx.actor().run.clone() {
        let learned = Learned::from(tx, before);
        learned.keep(tx, &run)?;
        *lock(told) = learned;
    }
    output
}

/// Carries out a command and has what it did looked at: whether something forbids it, and only then
/// whether a person has to approve it.
fn guarded(
    tx: &mut Tx,
    op: &'static str,
    input: Value,
    f: impl FnOnce(&mut Tx, Value) -> Result<Value, Fault>,
) -> Result<Value, Fault> {
    let from = tx.events.len();
    let output = f(tx, input.clone())?;
    let did = tx.events[from..].to_vec();
    for g in tx.registry().guards.clone() {
        tx.as_system("whether something forbids it, whoever did it", |tx| g(tx, op, &did))?;
    }
    for c in tx.registry().checks.clone() {
        tx.as_system("what a command did is checked for others", |tx| c(tx, op, &input))?;
    }
    Ok(output)
}

impl Engine {
    pub fn new(registry: Registry, store: Arc<dyn Store>) -> Self {
        let (services, lookout) = (Services::default(), Lookout::default());
        Engine { registry, store, lookout, services, lines: Mutex::default() }
    }
    /// Lets operations reach `service` through [`View::service`]. See [`crate::service`].
    pub fn with<S: Send + Sync + 'static>(mut self, service: S) -> Self {
        self.services.add(service);
        self
    }
    /// The same service, for the parts of the server that are not operations.
    pub fn service<S: Send + Sync + 'static>(&self) -> Result<&S, Fault> {
        self.services.get()
    }
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Carries out one operation. `now` comes from the caller, in milliseconds since 1970.
    pub fn run(&self, realm: &str, request: Request, now: u64) -> Answer {
        let op = self
            .registry
            .ops
            .get(request.op.as_str())
            .cloned()
            .ok_or_else(|| Fault::invalid(format!("There is no operation called {}.", request.op)))?;
        op.belongs_in(realm)?;
        match op.run {
            Run::Query(f) => {
                let answer = self
                    .look(realm, request.actor.clone(), now, |view| {
                        access::may_run(view.state, view.actor(), op.name)?;
                        fields::check(&op, &request.input)?;
                        f(view, request.input.clone())
                    })
                    .map(|(output, seq)| Reply { seq, output, events: Vec::new(), repeated: false });
                self.refused(realm, &request.actor, &op, &answer, now)?;
                answer
            }
            Run::Command(f) => {
                let (actor, preview) = (request.actor.clone(), request.preview);
                let prepared = match op.prepare.filter(|_| !request.preview) {
                    Some(prepare) => self.prepare(realm, &op, prepare, &request, now)?,
                    None => Value::Null,
                };
                let learned = Noted::default();
                let (told, kind) = (Arc::clone(&learned), op.clone());
                let answer = self.line_up(
                    realm,
                    Box::new(move |engine, state, head, log| {
                        engine.command(&op, f, request, prepared, now, state, head, log, &told)
                    }),
                );
                // A refusal or a preview commits nothing, but what it says was still read.
                let learned = lock(&learned).clone();
                self.remember(realm, &actor, learned, now)?;
                if !preview {
                    self.refused(realm, &actor, &kind, &answer, now)?;
                }
                answer
            }
        }
    }

    /// Tells whoever keeps track of such refusals. If that fails, the refusal stands all the same, and
    /// only the record of it is missing, unless the refusal promises it.
    fn refused(&self, realm: &str, who: &Actor, op: &OpInfo, answer: &Answer, now: u64) -> Result<(), Fault> {
        let Err(Fault::Refused(r)) = answer else { return Ok(()) };
        for on in self.registry.refusals.iter().filter(|on| (on.wants)(r)) {
            let (keep, who, r, name) = (on.keep, who.author(), r.clone(), op.name);
            match on.worth {
                Some(worth) => {
                    let look = |v: &View| v.as_system("only whether to keep it", |v| worth(v, &who, name));
                    if !matches!(self.look(realm, Actor::nobody("system"), now, look), Ok((true, _))) {
                        continue;
                    }
                }
                None if op.is_query() => continue,
                None => {}
            }
            let kept =
                self.system(realm, "refusal.kept", now, move |tx| keep(tx, &who, name, &r).map(|()| Value::Null));
            if on.promised {
                kept?;
            }
        }
        Ok(())
    }

    /// What a command does before it waits for its turn. If it is refused here, it gets its answer
    /// then, by the state of that moment.
    fn prepare(&self, realm: &str, op: &OpInfo, prepare: Prepare, request: &Request, now: u64) -> Result<Value, Fault> {
        let look = |view: &View| {
            access::may_run(view.state, view.actor(), op.name)?;
            fields::check(op, &request.input)?;
            prepare(view, request.input.clone())
        };
        match self.look(realm, request.actor.clone(), now, look).and_then(|(later, _)| later()) {
            Ok(prepared) => Ok(prepared),
            Err(Fault::Store(e)) => Err(Fault::Store(e)),
            Err(_) => Ok(Value::Null),
        }
    }

    /// Remembers what the actor's run learned, before it is given that.
    fn remember(&self, realm: &str, actor: &Actor, learned: Learned, now: u64) -> Result<(), Fault> {
        let Some(run) = actor.run.clone().filter(|_| !learned.is_nothing()) else { return Ok(()) };
        let known = |v: &View| {
            for p in &learned.places {
                if !crate::reads::is_known(v.state, &run, p)? {
                    return Ok(false);
                }
            }
            Ok(!learned.untrusted || v.is_untrusted_run(&run)?)
        };
        if self.look(realm, Actor::nobody("system"), now, known)?.0 {
            return Ok(());
        }
        self.system(realm, "run.read", now, move |tx| {
            learned.keep(tx, &run)?;
            Ok(Value::Null)
        })?;
        Ok(())
    }

    /// Carries out one command as the last part of something larger, all in one commit: `before`
    /// can still call it off, and `after` keeps what it answered. The log shows it as done by the
    /// request's actor. This is how a workflow's step has its effect and is finished at the same
    /// moment, so that it can neither happen twice nor after its run was stopped (G11, WF-15).
    ///
    /// `before` and `after` are Plumbline's own bookkeeping and are not checked against the actor's
    /// access. The command is.
    pub fn run_within(
        &self,
        realm: &str,
        request: Request,
        now: u64,
        before: impl FnOnce(&mut Tx) -> Result<(), Fault> + Send + 'static,
        after: impl FnOnce(&mut Tx, &Value) -> Result<(), Fault> + Send + 'static,
    ) -> Answer {
        let Some(op) = self.registry.ops.get(request.op.as_str()) else {
            return Err(Fault::invalid(format!("There is no operation called {}.", request.op)));
        };
        op.belongs_in(realm)?;
        let (name, needs_person, run) = (op.name, op.needs_person, op.run);
        let Request { actor, input, .. } = request;
        if needs_person && !actor.in_person {
            return Err(Fault::needs_person());
        }
        fields::check(op, &input)?;
        let (who, learned) = (actor.clone(), Noted::default());
        let told = Arc::clone(&learned);
        let all = move |tx: &mut Tx| {
            access::may_run(tx.state, tx.actor(), name)?;
            if matches!(run, Run::Command(_)) {
                access::may_change(tx.state, tx.actor(), name)?;
            }
            tx.as_system("keeping track of who asked for this", before)?;
            let output = noticing(tx, &told, |tx| match run {
                Run::Command(f) => guarded(tx, name, input, f),
                Run::Query(f) => f(tx, input),
            })?;
            tx.as_system("keeping track of who asked for this", |tx| after(tx, &output))?;
            Ok(output)
        };
        let answer = self.line_up(
            realm,
            Box::new(move |engine, state, head, log| engine.commit(name, actor, now, state, head, log, false, all)),
        );
        let learned = lock(&learned).clone();
        self.remember(realm, &who, learned, now)?;
        self.refused(realm, &who, op, &answer, now)?;
        answer
    }

    /// Reads as `actor`. Returns the log position that was read.
    pub fn look<T>(
        &self,
        realm: &str,
        actor: Actor,
        now: u64,
        f: impl FnMut(&View) -> Result<T, Fault>,
    ) -> Result<(T, u64), Fault> {
        self.look_at(realm, actor, now, f, false).map(|(seen, seq, _)| (seen, seq))
    }
    /// The same, with the version that was looked at and all that was read, if `trace` asks for it.
    fn look_at<T>(
        &self,
        realm: &str,
        actor: Actor,
        now: u64,
        mut f: impl FnMut(&View) -> Result<T, Fault>,
        trace: bool,
    ) -> Result<(T, u64, Option<Looked>), Fault> {
        let mut kept = None;
        let watched = watch::is_watching();
        let mut result = Err(Fault::Broken("the store did not read".into()));
        let mut learned = Learned::default();
        self.store
            .read(realm, &mut |snapshot| {
                let state = State::new(realm, snapshot, &self.services);
                result = head(&state).and_then(|h| {
                    let view = View::showing(&state, &self.registry, actor.clone(), now.max(h.clock))?;
                    let before = view.in_untrusted_run();
                    let seen = f(&view);
                    learned = Learned::from(&view, before);
                    Ok((seen?, h.seq))
                });
                if trace || watched {
                    let (version, from) = (snapshot.version(), state.into_footprint());
                    if watched {
                        watch::note(realm, version, &from);
                    }
                    kept = Some(Looked { at: version, from });
                }
                Ok(())
            })
            .inspect_err(|_| watch::lose())?;
        self.remember(realm, &actor, learned, now)?;
        result.map(|(seen, seq)| (seen, seq, kept))
    }
    /// The answer to something that changes nothing, and what it was made from, so that whoever
    /// shows it knows when to ask again. See [`crate::watch`].
    pub fn answer(&self, realm: &str, actor: Actor, op: &str, input: &Value, now: u64) -> Result<Answered, Fault> {
        let not_a_question = || Fault::invalid(format!("{op} is not something to read."));
        let op = self.registry.ops.get(op).ok_or_else(not_a_question)?;
        let Run::Query(f) = op.run else { return Err(not_a_question()) };
        op.belongs_in(realm)?;
        let ask = |view: &View| {
            access::may_run(view.state, view.actor(), op.name)?;
            fields::check(op, input)?;
            f(view, input.clone())
        };
        let (output, seq, traced) = self.look_at(realm, actor, now, ask, true)?;
        let Looked { at: version, from } = traced.ok_or_else(|| Fault::Broken("the store did not read".into()))?;
        Ok(Answered { output, seq, version, from })
    }
    /// What was written to an organization's state after version `since`.
    pub fn written(&self, realm: &str, since: u64) -> Result<Written, Fault> {
        let mut found = Err(Fault::Broken("the store did not read".into()));
        self.store.read(realm, &mut |s| {
            let keys = s.written(since)?;
            let head = head(&State::new(realm, s, &self.services));
            found = head.map(|h| Written { version: s.version(), seq: h.seq, keys });
            Ok(())
        })?;
        found
    }

    /// The member and limits behind an access token, if it is good (ACC-6).
    pub fn sign_in(&self, realm: &str, secret: &str, route: &str, now: u64) -> Result<Actor, Fault> {
        let hash = sha256_hex(secret.as_bytes());
        let (token, _) = self.look(realm, Actor::nobody(route), now, |v| v.state.get::<Token>(&hash))?;
        let ends = |t: &Token| t.for_run.is_none() && t.connection.is_none();
        let ran_out = token.as_ref().is_some_and(|t| ends(t) && t.expires.is_some_and(|e| now >= e));
        let of_run = token.as_ref().is_some_and(|t| t.for_run.is_some());
        match token.filter(|t| t.expires.is_none_or(|e| now < e)) {
            Some(t) => {
                // Close enough to be useful, and not a commit for every request.
                const OFTEN: u64 = 5 * 60 * 1000;
                if t.last_used.is_none_or(|u| u + OFTEN <= now) {
                    // Knowing when it was used is not worth refusing the request for, or waiting.
                    let used = move |tx: &mut Tx| {
                        let is_new = |t: &Token| t.last_used.is_none_or(|u| u + OFTEN <= tx.now());
                        if let Some(mut t) = tx.get::<Token>(&hash)?.filter(is_new) {
                            t.last_used = Some(tx.now());
                            tx.put(&t)?;
                            tx.put(&Here { member: t.member, at: tx.now() })?;
                        }
                        Ok(Value::Null)
                    };
                    self.leave(realm, "token.used", now, used);
                }
                let client = Some(t.client());
                let mut actor = Actor { client, caps: t.caps, ..Actor::member(&t.member, route) };
                if let Some(r) = t.for_run {
                    (actor.run, actor.asked_by, actor.owner) = (Some(r.run), r.asked_by, r.owner);
                    (actor.when_untrusted, actor.helps) = (r.when_untrusted, r.helps);
                }
                Ok(actor)
            }
            // Whoever has the secret may know that.
            None if ran_out => Err(Fault::refuse(
                RefusalCode::SignIn,
                "This access token ran out. Whoever made it can let it work longer for a week after that, and nothing changes here. After that a new one is needed.",
            )),
            None if of_run => Err(Fault::refuse(
                RefusalCode::SignIn,
                "This access belongs to a run that is paused, or used up its time, so nothing can be done with it now. If the run goes on, do this again then.",
            )),
            None => Err(Fault::refuse(
                RefusalCode::SignIn,
                "This access token is not valid. It may have expired or been revoked. Create a new one.",
            )),
        }
    }

    /// Runs `f` as the system, outside any operation: setting up an organization, for example.
    pub fn system(
        &self,
        realm: &str,
        name: &'static str,
        now: u64,
        f: impl FnOnce(&mut Tx) -> Result<Value, Fault> + Send + 'static,
    ) -> Answer {
        self.line_up(realm, Self::for_itself(name, now, f))
    }
    fn for_itself(
        name: &'static str,
        now: u64,
        f: impl FnOnce(&mut Tx) -> Result<Value, Fault> + Send + 'static,
    ) -> Work {
        Box::new(move |engine, state, head, log| {
            let actor = Actor::member("", "system");
            let run = |tx: &mut Tx| tx.as_system("work Plumbline does for itself", f);
            engine.commit(name, actor, now, state, head, log, false, run)
        })
    }

    /// Runs `f` as `actor`, checked like any operation, for a route that knows something no input
    /// could be trusted to say, such as which bytes it just received. Everything else an actor can
    /// do is a registered operation.
    pub fn act(
        &self,
        realm: &str,
        name: &'static str,
        actor: Actor,
        now: u64,
        f: impl FnOnce(&mut Tx) -> Result<Value, Fault> + Send + 'static,
    ) -> Answer {
        self.line_up(
            realm,
            Box::new(move |engine, state, head, log| {
                access::may_run(state, &actor, name)?;
                access::may_change(state, &actor, name)?;
                let f = |tx: &mut Tx| noticing(tx, &Noted::default(), f);
                engine.commit(name, actor, now, state, head, log, false, f)
            }),
        )
    }

    /// The next piece of work of this kind for a worker to do, held for `duration` milliseconds.
    pub fn take_effect(
        &self,
        realm: &str,
        kind: &str,
        worker: &str,
        duration: u64,
        now: u64,
    ) -> Result<Option<Effect>, Fault> {
        if !self.is_due(realm, kind, now)? {
            return Ok(None);
        }
        let (kind, worker) = (kind.to_owned(), worker.to_owned());
        let r = self.system(realm, "effects.take", now, move |tx| {
            Ok(serde_json::to_value(outbox::take(tx, &kind, &worker, duration)?)?)
        })?;
        Ok(serde_json::from_value(r.output)?)
    }
    /// Brings back the result. False if it was already brought back.
    pub fn finish_effect(&self, realm: &str, effect: &Effect, result: Value, now: u64) -> Result<bool, Fault> {
        let on = *self
            .registry
            .effects
            .get(effect.kind.as_str())
            .ok_or_else(|| Fault::Broken(format!("effect {} is not in the registry", effect.kind)))?;
        let id = effect.id.clone();
        let r =
            self.system(realm, "effects.finish", now, move |tx| Ok(outbox::finish(tx, &id, &result, on)?.into()))?;
        Ok(r.output == Value::Bool(true))
    }

    /// Whether there is work of this kind to do. Reads only, so asking often costs little.
    fn is_due(&self, realm: &str, kind: &str, now: u64) -> Result<bool, Fault> {
        Ok(!self.due(realm, [kind], now)?.is_empty())
    }
    fn due<'k>(
        &self,
        realm: &str,
        kinds: impl IntoIterator<Item = &'k str> + Clone,
        now: u64,
    ) -> Result<Vec<&'k str>, Fault> {
        let look = |v: &View| {
            let closing = closing::closing(v.state)?.is_some();
            let mut due = Vec::new();
            for kind in kinds.clone().into_iter().filter(|k| !closing || *k == closing::STILL) {
                if v.as_system("finding work shows nobody anything", |v| outbox::is_due(v, kind))? {
                    due.push(kind);
                }
            }
            Ok(due)
        };
        Ok(self.look(realm, Actor::nobody("system"), now, look)?.0)
    }
    /// The kinds of timers of which one is due, found in one look.
    pub fn timers_due(&self, realm: &str, now: u64) -> Result<Vec<&'static str>, Fault> {
        self.due(realm, self.registry.timers.keys().copied(), now)
    }
    /// Rings the first timer of this kind that is due, in one commit with what it leads to. If
    /// that fails, it is put off for a minute, so that one defect does not hold up the others.
    pub fn ring(&self, realm: &str, kind: &str, now: u64) -> Result<bool, Fault> {
        const PUT_OFF: u64 = 60_000;
        let Some((&kind, &on_due)) = self.registry.timers.get_key_value(kind) else {
            return Err(Fault::Broken(format!("timer {kind} is not in the registry")));
        };
        if !self.is_due(realm, kind, now)? {
            return Ok(false);
        }
        let rung = self.system(realm, "timers.ring", now, move |tx| {
            let Some(e) = outbox::take(tx, kind, "timer", PUT_OFF)? else { return Ok(false.into()) };
            tx.remove(&e)?;
            on_due(tx, &e.payload)?;
            Ok(true.into())
        });
        match rung {
            Ok(r) => Ok(r.output == Value::Bool(true)),
            Err(Fault::Store(e)) => Err(Fault::Store(e)),
            Err(defect) => {
                self.take_effect(realm, kind, "timer", PUT_OFF, now)?;
                Err(defect)
            }
        }
    }
    /// Erases everything about an organization whose time to be restored is over. Nobody can bring
    /// it back, not even from the log. False if it is not to be erased.
    pub fn erase(&self, realm: &str) -> Result<bool, Fault> {
        watch::lose();
        let mut result = Ok(false);
        let erased = self.store.erase(realm, &mut |snapshot| {
            let state = State::new(realm, snapshot, &self.services);
            result = closing::closing(&state).map(|c| c.is_some_and(|c| c.over));
            Ok(matches!(result, Ok(true)))
        })?;
        result.map(|_| erased)
    }
    /// Every organization there is.
    pub fn realms(&self) -> Result<Vec<String>, Fault> {
        Ok(self.store.realms()?)
    }

    /// What happened, for several people at once, who see what they can see now. One read of the log
    /// serves all of them.
    pub fn tell(&self, realm: &str, who: &[Listener], limit: usize, now: u64) -> Result<Told, Fault> {
        let mut told = Err(Fault::Broken("the store did not read".into()));
        let mut learned = Vec::new();
        let from = who.iter().map(|l| l.after).min().unwrap_or(0);
        watch::lose();
        self.store.read(realm, &mut |snapshot| {
            let state = State::new(realm, snapshot, &self.services);
            told = (|| {
                let now = now.max(head(&state)?.clock);
                let records = snapshot.log(from, limit)?;
                let (at, more) = (records.last().map_or(from, |r| r.seq), records.len() == limit);
                let about_access = |op: &str| {
                    ["access.", "member.", "scim.", "policy.", "moderation."].iter().any(|a| op.starts_with(a))
                };
                let access_changed = records.iter().any(|r| about_access(&r.op));
                let happened: Vec<Happened> = records.into_iter().flat_map(Happened::all).collect();
                let mut shown = Vec::new();
                for l in who {
                    let view = View::new(&state, &self.registry, l.actor.clone(), now)?;
                    let before = view.in_untrusted_run();
                    let mut theirs = Vec::new();
                    // From the newest, which is all that some want.
                    for (n, h) in happened.iter().enumerate().rev().take_while(|(_, h)| h.seq > l.after) {
                        if view.shows(&h.event.scope)? {
                            theirs.push(n);
                            if l.only_newest {
                                break;
                            }
                        }
                    }
                    theirs.reverse();
                    shown.push(theirs);
                    learned.push((&l.actor, Learned::from(&view, before)));
                }
                Ok(Told { happened, shown, at, more, access_changed })
            })();
            Ok(())
        })?;
        for (actor, learned) in learned {
            self.remember(realm, actor, learned, now)?;
        }
        told
    }

    /// Shows `see` every value that an organization has stored, as they were at one moment. Only for
    /// looking after storage: what it reads must not be shown to anyone.
    pub fn each_value(&self, realm: &str, see: &mut dyn FnMut(&[u8])) -> Result<(), Fault> {
        watch::lose();
        self.store.read(realm, &mut |snapshot| {
            let mut after: Option<Vec<u8>> = None;
            loop {
                let pairs = snapshot.pass(after.as_deref(), 1000)?;
                pairs.iter().for_each(|(_, value)| see(value));
                let Some((last, _)) = pairs.into_iter().last() else { return Ok(()) };
                after = Some(last);
            }
        })?;
        Ok(())
    }

    /// Waits for a turn. Whoever finds nobody working does the work for everyone waiting, so many
    /// simultaneous commands share one commit (QUAL-3).
    fn line_up(&self, realm: &str, work: Work) -> Answer {
        watch::lose();
        let line = Arc::clone(lock(&self.lines).entry(realm.to_owned()).or_default());
        let (tell, told) = channel();
        {
            let mut l = lock(&line);
            l.waiting.push_back((tell.clone(), work));
            if !l.busy {
                l.busy = true;
                let _ = tell.send(Turn::Lead);
            }
        }
        // While this one waits it holds a sender itself, so the channel cannot close.
        while let Ok(turn) = told.recv() {
            match turn {
                Turn::Answer(answer) => return answer,
                Turn::Lead => {
                    self.work_off(realm, &line);
                }
            }
        }
        drop(tell);
        Err(Fault::Broken("the line closed".into()))
    }

    /// Does the work of those who wait, and lets the next one lead.
    fn work_off(&self, realm: &str, line: &Mutex<Line>) {
        loop {
            let batch: Vec<Job> = {
                let mut l = lock(line);
                let n = l.waiting.len().min(BATCH);
                l.waiting.drain(..n).collect()
            };
            for (to, answer) in self.batch(realm, batch) {
                let _ = to.send(Turn::Answer(answer));
            }
            let mut l = lock(line);
            match l.waiting.front() {
                // Fails for work that was left here, whose owner is gone. Then go on in its place.
                Some((next, _)) if next.send(Turn::Lead).is_err() => {}
                Some(_) => return,
                None => {
                    l.busy = false;
                    return;
                }
            }
        }
    }
    /// The same as [`Engine::system`] for something that nobody waits for. Whoever works at the
    /// moment does it too, so a question that has to note something does not wait for a commit of
    /// others. It is lost if the server stops before, or if the commit that it shares fails.
    pub fn leave(
        &self,
        realm: &str,
        name: &'static str,
        now: u64,
        f: impl FnOnce(&mut Tx) -> Result<Value, Fault> + Send + 'static,
    ) {
        watch::lose();
        let work = Self::for_itself(name, now, f);
        let line = Arc::clone(lock(&self.lines).entry(realm.to_owned()).or_default());
        {
            let mut l = lock(&line);
            l.waiting.push_back((channel().0, work));
            if std::mem::replace(&mut l.busy, true) {
                return;
            }
        }
        self.work_off(realm, &line);
    }

    fn batch(&self, realm: &str, batch: Vec<Job>) -> Vec<(Sender<Turn>, Answer)> {
        let everyone: Vec<Sender<Turn>> = batch.iter().map(|(to, _)| to.clone()).collect();
        let mut batch = Some(batch);
        let mut answers = Vec::new();
        let done = self.store.transact(realm, &mut |snapshot| {
            let state = State::new(realm, snapshot, &self.services);
            let mut head = match head(&state) {
                Ok(h) => Head { realm: realm.to_owned(), ..h },
                Err(Fault::Store(e)) => return Err(e),
                Err(other) => return Err(StoreError::Unavailable(format!("{other:?}"))),
            };
            let mut records = Vec::new();
            for (to, job) in batch.take().unwrap_or_default() {
                // A defect in one command must not take the others with it.
                let answer = catch_unwind(AssertUnwindSafe(|| job(self, &state, &mut head, &mut records)))
                    .unwrap_or_else(|_| Err(Fault::Broken("the operation stopped unexpectedly".into())));
                state.discard();
                answers.push((to, answer));
            }
            if records.is_empty() {
                return Ok(None);
            }
            Ok(Some(Commit { records, writes: state.into_writes() }))
        });
        match done {
            Ok(()) => answers,
            Err(e) => everyone.into_iter().map(|to| (to, Err(Fault::Store(e.clone())))).collect(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn command(
        &self,
        op: &OpInfo,
        f: fn(&mut Tx, Value) -> Result<Value, Fault>,
        request: Request,
        prepared: Value,
        now: u64,
        state: &State,
        head: &mut Head,
        log: &mut Vec<LogRecord>,
        told: &Noted,
    ) -> Answer {
        let Request { actor, input, key, expect, preview, .. } = request;
        // Only compared with other requests that have this key.
        let asked = match &key {
            Some(_) => sha256_hex(&serde_json::to_vec(&(op.name, in_order(&input)))?),
            None => String::new(),
        };
        let done_key = key.map(|k| encode(&("done", &actor.member, k)));
        let done = done_key.as_ref().map(|k| state.get_raw(k)).transpose()?.flatten();
        let done: Option<Done> = done.map(|d| serde_json::from_slice(&d)).transpose()?;
        // Whoever deleted the organization and did not hear the answer asks again, and it is done.
        let closed = op.name == crate::closing::CLOSES && done.as_ref().is_some_and(|d| d.asked == asked);
        if !closed {
            access::may_run(state, &actor, op.name)?;
            access::may_change(state, &actor, op.name)?;
        }
        if let Some(done) = done {
            return if done.asked == asked {
                Ok(Reply { seq: done.seq, output: done.output, events: done.events, repeated: true })
            } else {
                Err(Fault::refuse(
                    RefusalCode::KeyReused,
                    "This key was already used for a different request. Use a new one.",
                ))
            };
        }
        fields::check(op, &input)?;
        // After the keys, so that a program that asked can learn what came of it once the person
        // confirmed it.
        if op.needs_person && !actor.in_person {
            return Err(Fault::needs_person());
        }
        let end = head.seq;
        self.commit(op.name, actor, now, state, head, log, preview, |tx| {
            if let Some((subject, version)) = expect {
                let at = tx.version(&subject)?;
                // Any position of the log at which it was read will do, such as the `seq` of the answer.
                if at > version || version > end {
                    return Err(Fault::refuse(
                        RefusalCode::Stale,
                        "This changed since you last read it. Read it again, then decide.",
                    )
                    .with(serde_json::json!({ "subject": subject, "version": at })));
                }
            }
            tx.prepared = prepared;
            let output = noticing(tx, told, |tx| guarded(tx, op.name, input, f))?;
            // What someone does with their own inbox or settings is no matter for others.
            if tx.events.iter().any(|e| !e.scope.0.starts_with("member:")) {
                crate::moderation::count(tx)?;
            }
            Ok(output)
        })
        .and_then(|reply| {
            if let (Some(k), false) = (done_key, preview) {
                let done = Done { seq: reply.seq, asked, output: reply.output.clone(), events: reply.events.clone() };
                state.put_raw(k, Some(serde_json::to_vec(&done)?));
                state.accept();
            }
            Ok(reply)
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn commit(
        &self,
        op: &str,
        actor: Actor,
        now: u64,
        state: &State,
        head: &mut Head,
        log: &mut Vec<LogRecord>,
        preview: bool,
        f: impl FnOnce(&mut Tx) -> Result<Value, Fault>,
    ) -> Answer {
        let next =
            Head { seq: head.seq + 1, hash: String::new(), clock: now.max(head.clock), realm: head.realm.clone() };
        let view = View::new(state, &self.registry, actor.clone(), next.clock)?;
        let mut tx = Tx::new(view, next.seq);
        let output = f(&mut tx)?;
        let mut from = 0;
        for depth in 0.. {
            let new = tx.events[from..].to_vec();
            if new.is_empty() {
                break;
            }
            if depth == DEPTH {
                return Err(Fault::Broken(format!("{op}: reactions did not settle")));
            }
            from = tx.events.len();
            for e in &new {
                for react in &self.registry.reactions {
                    tx.as_system("a consequence of an allowed action", |tx| react(tx, e))?;
                }
            }
        }
        let events = tx.events;
        let seq = next.seq;
        if preview {
            state.discard();
            return Ok(Reply { seq: head.seq, output, events, repeated: false });
        }
        let mut record = LogRecord {
            realm: next.realm.clone(),
            seq,
            previous: head.hash.clone(),
            at: next.clock,
            actor,
            op: op.to_owned(),
            events: events.clone(),
            hash: String::new(),
        };
        record.hash = record.compute_hash()?;
        *head = Head { hash: record.hash.clone(), ..next };
        state.put_raw(encode(HEAD), Some(serde_json::to_vec(&*head)?));
        state.accept();
        log.push(record);
        Ok(Reply { seq, output, events, repeated: false })
    }
}

/// The same request, however whoever sent it ordered its fields.
fn in_order(v: &Value) -> Value {
    match v {
        Value::Object(o) => {
            let all: BTreeMap<&String, Value> = o.iter().map(|(k, v)| (k, in_order(v))).collect();
            all.into_iter().map(|(k, v)| (k.clone(), v)).collect()
        }
        Value::Array(a) => a.iter().map(in_order).collect(),
        other => other.clone(),
    }
}
