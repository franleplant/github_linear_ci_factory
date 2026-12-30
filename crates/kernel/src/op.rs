//! Operations: every view and every action, declared once.
//!
//! The web client, the MCP tools, the HTTP API, the command line and the parity page are all
//! generated from the [`Registry`], so a feature that exists for one exists for all (G15, MCP-1).

use crate::engine::Engine;
use crate::event::{Event, EventType};
use crate::follow::Follower;
use crate::store::StoreError;
use crate::tx::{Tx, View};
use schemars::{JsonSchema, Schema, schema_for};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::BTreeMap;
use std::ops::Deref;
use std::sync::{Arc, LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RefusalCode {
    /// It does not exist, or the caller may not know that it does.
    NotFound,
    Forbidden,
    Invalid,
    /// The object is not in a state that allows this.
    Conflict,
    /// The object changed since the version the caller expected.
    Stale,
    /// The repeat key was already used for something else.
    KeyReused,
    /// The caller is not signed in.
    SignIn,
    /// A person has to confirm this themselves.
    NeedsPerson,
}

/// Why something was not done, in words the person or agent asking can act on (MCP-8).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Refusal {
    pub code: RefusalCode,
    /// What is wrong and what to do instead.
    pub message: String,
    /// Facts behind the message, such as who holds the ticket.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub detail: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    Refused(Refusal),
    Store(StoreError),
    /// Stored data could not be read, or an area broke a kernel rule. Always a defect.
    Broken(String),
}

impl Fault {
    pub fn refuse(code: RefusalCode, message: impl Into<String>) -> Self {
        Fault::Refused(Refusal { code, message: message.into(), detail: Value::Null })
    }
    pub fn not_found(what: &str) -> Self {
        Self::refuse(RefusalCode::NotFound, format!("There is no {what} here, or you do not have access to it."))
    }
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::refuse(RefusalCode::Invalid, message)
    }
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::refuse(RefusalCode::Conflict, message)
    }
    pub fn needs_person() -> Self {
        Self::refuse(RefusalCode::NeedsPerson, "A person has to confirm this in Plumbline with their own sign-in.")
    }
    pub fn with(mut self, facts: impl Serialize) -> Self {
        if let Fault::Refused(r) = &mut self {
            r.detail = serde_json::to_value(facts).unwrap_or_default();
        }
        self
    }
}
impl From<StoreError> for Fault {
    fn from(e: StoreError) -> Self {
        Fault::Store(e)
    }
}
impl From<serde_json::Error> for Fault {
    fn from(e: serde_json::Error) -> Self {
        Fault::Broken(e.to_string())
    }
}

/// The log that holds people's accounts, which belong to no one organization. No organization can
/// have this name, and only personal operations run in it.
pub const ACCOUNTS: &str = "accounts";

pub trait Operation: 'static {
    /// `area.verb`, such as `tickets.claim`. Permanent once released.
    const NAME: &'static str;
    /// What the button or view is called.
    const TITLE: &'static str;
    /// One or two sentences for a model choosing a tool and a person reading the reference.
    const ABOUT: &'static str;
    /// Deletes, merges, deploys or changes access: clients offer a preview first (MCP-10).
    const DESTRUCTIVE: bool = false;
    /// Only a person confirming with their own sign-in can do it (ACC-11, MCP-3). Over MCP the
    /// refusal carries a link for them. For a rule that depends on the object or on policy, check
    /// `actor().in_person` in `run` and refuse with [`Fault::needs_person`].
    const NEEDS_PERSON: bool = false;
    /// About the person's own account and not about an organization, so it runs in [`ACCOUNTS`],
    /// whichever organization they are looking at.
    const PERSONAL: bool = false;
    type In: DeserializeOwned + Serialize + JsonSchema;
    type Out: Serialize + DeserializeOwned + JsonSchema;
}

/// Changes something.
pub trait Command: Operation {
    /// Whether [`Command::prepare`] does anything.
    const PREPARES: bool = false;
    /// What takes long and changes no state, such as keeping a file. All commands of an organization
    /// wait for each other, and this is done before this one waits. It sees the state of that
    /// moment, so `run` still checks everything. What it returns does the work, when the state is no
    /// longer looked at, and `run` finds what came of that in [`Tx::prepared`].
    fn prepare(_: &View, _: Self::In) -> Result<Later, Fault> {
        Ok(Box::new(|| Ok(Value::Null)))
    }
    fn run(tx: &mut Tx, input: Self::In) -> Result<Self::Out, Fault>;
}

/// Reads something.
pub trait Query: Operation {
    fn run(view: &View, input: Self::In) -> Result<Self::Out, Fault>;
}

type RunCommand = fn(&mut Tx, Value) -> Result<Value, Fault>;
/// What a command does before it waits for its turn. See [`Command::prepare`].
pub type Later = Box<dyn FnOnce() -> Result<Value, Fault>>;
pub(crate) type Prepare = fn(&View, Value) -> Result<Later, Fault>;
type RunQuery = fn(&View, Value) -> Result<Value, Fault>;

#[derive(Clone, Copy)]
pub enum Run {
    Command(RunCommand),
    Query(RunQuery),
}

/// What an operation takes or gives, worked out when someone reads it. Simulations make engines by
/// the thousand, and describing every operation each time took most of theirs.
#[derive(Clone)]
pub struct Described(Arc<LazyLock<Schema>>);
impl Described {
    fn of<T: JsonSchema>() -> Self {
        Described(Arc::new(LazyLock::new(|| schema_for!(T))))
    }
    pub fn schema(&self) -> &Schema {
        &self.0
    }
}
impl Serialize for Described {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Schema::serialize(self, s)
    }
}
impl From<Described> for Value {
    fn from(d: Described) -> Value {
        Schema::clone(&d).into()
    }
}
impl Deref for Described {
    type Target = Schema;
    fn deref(&self) -> &Schema {
        &self.0
    }
}

#[derive(Clone)]
pub struct OpInfo {
    pub name: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    pub destructive: bool,
    pub needs_person: bool,
    pub personal: bool,
    pub input: Described,
    pub output: Described,
    pub run: Run,
    /// See [`Command::prepare`].
    pub prepare: Option<Prepare>,
}
impl OpInfo {
    pub fn is_query(&self) -> bool {
        matches!(self.run, Run::Query(_))
    }
    /// Keeps accounts and organizations apart.
    pub(crate) fn belongs_in(&self, realm: &str) -> Result<(), Fault> {
        match (self.personal, realm == ACCOUNTS) {
            (true, false) => Err(Fault::invalid(format!("{} is about an account and not an organization.", self.name))),
            (false, true) => Err(Fault::not_found("such organization")),
            _ => Ok(()),
        }
    }
}

#[derive(Clone)]
pub struct EventInfo {
    pub kind: &'static str,
    pub about: &'static str,
    pub data: Described,
}

/// How one area responds to another's events, inside the same commit.
pub type Reaction = fn(&mut Tx, &Event) -> Result<(), Fault>;
/// Looks at what a command itself did, before anything follows from it, and can still refuse it.
pub type Guard = fn(&mut Tx, operation: &str, did: &[Event]) -> Result<(), Fault>;
/// What to do with the result of work done outside the log. See [`crate::outbox`].
pub type OnResult = fn(&mut Tx, payload: &Value, result: &Value) -> Result<(), Fault>;

/// What to do when a time set with [`Tx::at`] comes. It cannot be taken back once set, so check
/// here whether it still applies.
pub type OnDue = fn(&mut Tx, payload: &Value) -> Result<(), Fault>;
/// One piece of work that Plumbline does by itself outside the log, such as calling another service.
/// Answers whether there was anything to do. Every server runs all of them for every
/// organization, so what they do has to go through the outbox.
pub type Worker = fn(&Engine, realm: &str, now: u64) -> Result<bool, Fault>;
/// Looks at what a command did and would keep, and can still call it off. It is not called for what
/// Plumbline does by itself.
pub type Check = fn(&mut Tx, operation: &'static str, input: &Value) -> Result<(), Fault>;
/// `operation` is what was refused.
pub type KeepRefusal = fn(&mut Tx, who: &crate::Author, operation: &'static str, &Refusal) -> Result<(), Fault>;
/// Whether there is something to keep. Looks only, so that most refusals write nothing.
pub type WorthKeeping = fn(&View, who: &crate::Author, operation: &'static str) -> Result<bool, Fault>;
#[derive(Clone, Copy)]
pub struct OnRefusal {
    pub wants: fn(&Refusal) -> bool,
    pub worth: Option<WorthKeeping>,
    pub keep: KeepRefusal,
    /// The refusal says that this happened, so it is not given if this fails.
    pub promised: bool,
}

#[derive(Clone, Default)]
pub struct Registry {
    pub ops: BTreeMap<&'static str, OpInfo>,
    pub events: BTreeMap<&'static str, EventInfo>,
    pub reactions: Vec<Reaction>,
    pub guards: Vec<Guard>,
    pub followers: BTreeMap<&'static str, Follower>,
    pub effects: BTreeMap<&'static str, OnResult>,
    pub timers: BTreeMap<&'static str, OnDue>,
    pub workers: BTreeMap<&'static str, Worker>,
    pub refusals: Vec<OnRefusal>,
    pub checks: Vec<Check>,
    pub(crate) put_again: BTreeMap<&'static str, crate::again::Again>,
    /// Two things registered under one name. Checked by a test over the whole product.
    pub duplicates: Vec<&'static str>,
}

fn input<T: DeserializeOwned + JsonSchema>(v: Value) -> Result<T, Fault> {
    let v = if v.is_null() { Value::Object(Default::default()) } else { v };
    T::deserialize(&v).map_err(|e| {
        // What Rust says about it names types that nobody outside can look up.
        let said = crate::fields::wrong(schema_for!(T).as_value(), &v);
        Fault::invalid(said.unwrap_or_else(|| format!("The input is not right: {e}.")))
    })
}

impl Registry {
    pub fn command<C: Command>(self) -> Self {
        let prepare: Prepare = |view, v| C::prepare(view, input(v)?);
        self.op::<C>(
            Run::Command(|tx, v| Ok(serde_json::to_value(C::run(tx, input(v)?)?)?)),
            C::PREPARES.then_some(prepare),
        )
    }
    pub fn query<Q: Query>(self) -> Self {
        self.op::<Q>(Run::Query(|view, v| Ok(serde_json::to_value(Q::run(view, input(v)?)?)?)), None)
    }
    fn op<O: Operation>(mut self, run: Run, prepare: Option<Prepare>) -> Self {
        let info = OpInfo {
            name: O::NAME,
            title: O::TITLE,
            about: O::ABOUT,
            destructive: O::DESTRUCTIVE,
            needs_person: O::NEEDS_PERSON,
            personal: O::PERSONAL,
            input: Described::of::<O::In>(),
            output: Described::of::<O::Out>(),
            run,
            prepare,
        };
        if self.ops.insert(O::NAME, info).is_some() {
            self.duplicates.push(O::NAME);
        }
        self
    }
    pub fn event<E: EventType>(mut self) -> Self {
        let info = EventInfo { kind: E::KIND, about: E::ABOUT, data: Described::of::<E>() };
        if self.events.insert(E::KIND, info).is_some() {
            self.duplicates.push(E::KIND);
        }
        self
    }
    /// Something that has to be true together with the command: it runs in the same commit, and if
    /// it fails, so does the command. Anything a push or a merge can do without is a follower
    /// instead (QUAL-4). See [`crate::follow`].
    pub fn reaction(mut self, r: Reaction) -> Self {
        self.reactions.push(r);
        self
    }
    /// Something that has to be true of every command, whichever it is. It runs in the same commit.
    pub fn guard(mut self, g: Guard) -> Self {
        self.guards.push(g);
        self
    }
    pub fn effect(mut self, kind: &'static str, on_result: OnResult) -> Self {
        if self.effects.insert(kind, on_result).is_some() {
            self.duplicates.push(kind);
        }
        self
    }
    pub fn timer(mut self, kind: &'static str, on_due: OnDue) -> Self {
        if self.timers.insert(kind, on_due).is_some() {
            self.duplicates.push(kind);
        }
        self
    }
    /// Runs after every command, before its consequences and in the same commit, for a preview too. A
    /// refusal undoes the command.
    pub fn check(mut self, c: Check) -> Self {
        self.checks.push(c);
        self
    }
    /// `keep` hears of every refusal that `wants` picks, with who was refused. What was refused left
    /// nothing behind, so this runs by itself afterwards, and not for a preview. It is for keeping
    /// track, and a refusal stands whether or not this works.
    pub fn refusal(mut self, wants: fn(&Refusal) -> bool, keep: KeepRefusal) -> Self {
        self.refusals.push(OnRefusal { wants, worth: None, keep, promised: false });
        self
    }
    /// The same for refusals that are often nothing to keep, which `worth` finds out without a commit. It
    /// also hears of what was refused to look at.
    pub fn refusal_worth(mut self, wants: fn(&Refusal) -> bool, worth: WorthKeeping, keep: KeepRefusal) -> Self {
        self.refusals.push(OnRefusal { wants, worth: Some(worth), keep, promised: false });
        self
    }
    /// The same for a refusal that says what `keep` does, such as that people are asked now. If that
    /// fails, whoever is refused gets that answer instead, and can try again.
    pub fn refusal_that_does(mut self, wants: fn(&Refusal) -> bool, keep: KeepRefusal) -> Self {
        self.refusals.push(OnRefusal { wants, worth: None, keep, promised: true });
        self
    }
    pub fn worker(mut self, name: &'static str, w: Worker) -> Self {
        if self.workers.insert(name, w).is_some() {
            self.duplicates.push(name);
        }
        self
    }
}
