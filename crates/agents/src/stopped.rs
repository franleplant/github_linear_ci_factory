//! Connected services that do not let agents in or do not answer, while work waits for them (FAC-19). What an
//! agent wanted there stays undone, and is done as soon as the service is right again. One of those that wait
//! tries it now and then. Whoever manages the connection hears of it once, and can also let them go on without.

use crate::connections::{self, Connection};
use crate::work::{self, At, Heard, Part, Phase, Session, Wish};
use crate::{event, operation};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use workflows::engine;

const WHY: &str = "what waits for a service goes on once that is right again, whoever started it";
const AGAIN: &str = "connections.again";
const MINUTE: u64 = 60_000;
/// The longest between two tries, in minutes.
const RARELY: u64 = 15;
/// One that is only busy often answers again soon, and nobody can do anything about it.
const SOON: u64 = 5 * MINUTE;
/// Nobody did anything about it for so long that the agents had better go on without it.
const ENOUGH: u64 = 3 * 24 * 60 * MINUTE;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<TryAgain>().command::<GoWithout>().timer(AGAIN, again).event::<StopsWork>().event::<StopsNothing>()
}
event!(StopsWork "connection.stops_work" "A connected service does not let agents in, or has not answered for a while, and their work waits for it." { connection: String });
event!(StopsNothing "connection.stops_nothing" "No work waits for a connected service any more: it is right again, or the agents go on without it." { connection: String });

/// Why nothing can be done there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ServiceStop")]
pub enum Cause {
    /// It does not accept the key. That does not get right by waiting.
    Key,
    /// It does not answer, or says that it cannot now.
    Silent,
}
/// A service that agents could not use, and what waits for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ServiceStopped")]
pub struct Stopped {
    pub connection: String,
    pub cause: Cause,
    pub since: u64,
    /// How often it was tried again.
    pub tries: u32,
    /// Those who can do something about it were told.
    pub told: bool,
    /// Nobody waits for it any more. Agents hear at once that it does not work, until it does.
    pub without: bool,
    /// The steps of agents that wait for it, or try it now.
    pub waits: BTreeSet<At>,
}
impl Record for Stopped {
    const TABLE: &'static str = "connection_stopped";
    type Key = String;
    fn key(&self) -> String {
        self.connection.clone()
    }
    fn scope(&self) -> Scope {
        work::sealed()
    }
}
/// What a step of an agent waits for.
fn awaited(connection: &str) -> String {
    format!("service:{connection}")
}
fn waits(s: &Session, id: &str) -> usize {
    s.wanted.iter().filter(|w| w.awaits.as_deref() == Some(id)).count()
}
impl Stopped {
    fn say<E: EventType + Serialize>(&self, tx: &mut Tx, e: &E) -> Result<(), Fault> {
        let at = connections::place(&self.connection);
        tx.emit(&at, &at.0, e)
    }
    fn tell(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        if std::mem::replace(&mut self.told, true) {
            return Ok(());
        }
        self.say(tx, &StopsWork { connection: self.connection.clone() })
    }
    fn untell(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        if !std::mem::replace(&mut self.told, false) {
            return Ok(());
        }
        self.say(tx, &StopsNothing { connection: self.connection.clone() })
    }
    /// The steps that are still open. Work that ended meanwhile waits for nothing.
    fn open(&self, v: &View) -> Result<Vec<Session>, Fault> {
        let mut all = Vec::new();
        for at in &self.waits {
            if let Some(s) = v.get::<Session>(at)?.filter(|s| s.phase == Phase::Acting)
                && v.get::<workflows::model::Run>(&s.run)?.is_some_and(|r| !r.state.is_final())
            {
                all.push(s);
            }
        }
        all.sort_by_key(|s| s.seq);
        Ok(all)
    }
}

/// An agent could not do what it wanted there. Answers whether it waits, instead of hearing that.
pub(crate) fn begins(tx: &mut Tx, w: &Wish, connection: &str, cause: Cause) -> Result<bool, Fault> {
    let Some((mut s, _)) = work::undone(tx, w)? else { return Ok(true) };
    let old = tx.get::<Stopped>(&connection.to_owned())?;
    if s.rehearses || old.as_ref().is_some_and(|o| o.without) || !engine::can_wait(tx, &s.attempt())? {
        return Ok(false);
    }
    let is_new = old.is_none();
    let mut o = old.unwrap_or(Stopped {
        connection: connection.to_owned(),
        cause,
        since: tx.now(),
        tries: 0,
        told: false,
        without: false,
        waits: BTreeSet::new(),
    });
    o.cause = cause;
    if o.waits.insert(w.at.clone()) {
        let why = match cause {
            Cause::Key => "The service does not let agents in",
            Cause::Silent => "The service does not answer",
        };
        work::add(tx, &mut s, Part::Note(format!("{why}. It goes on by itself once that is right again.")))?;
        tx.put(&s)?;
    }
    if is_new {
        ring(tx, &o)?;
    }
    if cause == Cause::Key {
        o.tell(tx)?;
    }
    tx.put(&o)?;
    work::waits(tx, w, awaited(connection))?;
    Ok(true)
}
fn ring(tx: &mut Tx, o: &Stopped) -> Result<(), Fault> {
    let after = MINUTE * 2u64.saturating_pow(o.tries).min(RARELY);
    let which = json!({ "connection": o.connection, "since": o.since });
    tx.at(AGAIN, &connections::place(&o.connection), which, tx.now() + after).map(drop)
}
/// One of them tries. The others wait for what comes of that.
fn again(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    tx.as_system(WHY, |tx| {
        let id = payload["connection"].as_str().unwrap_or_default().to_owned();
        let Some(mut o) = tx.get::<Stopped>(&id)? else { return Ok(()) };
        if o.without || payload["since"].as_u64() != Some(o.since) {
            return Ok(());
        }
        let open = o.open(tx)?;
        if open.is_empty() {
            // It was stopped. The next that cannot get in begins this anew.
            o.untell(tx)?;
            return tx.remove(&o);
        }
        let for_long = tx.now().saturating_sub(o.since);
        if for_long >= ENOUGH {
            return go_without(tx, o, "Nobody has put it right for three days.");
        }
        o.tries += 1;
        if for_long >= SOON {
            o.tell(tx)?;
        }
        tx.put(&o)?;
        ring(tx, &o)?;
        tries(tx, &o, &open)
    })
}
fn tries(tx: &mut Tx, o: &Stopped, open: &[Session]) -> Result<(), Fault> {
    let id = awaited(&o.connection);
    match open.iter().find(|s| waits(s, &id) > 0) {
        Some(s) => work::again(tx, &s.at(), &id),
        None => Ok(()),
    }
}
/// It let someone in, or how it is reached was changed. What waited goes on, and waits again if that did not help.
pub(crate) fn ends(tx: &mut Tx, connection: &str) -> Result<(), Fault> {
    tx.as_system(WHY, |tx| {
        let Some(mut o) = tx.get::<Stopped>(&connection.to_owned())? else { return Ok(()) };
        o.untell(tx)?;
        tx.remove(&o)?;
        for s in o.open(tx)? {
            work::again(tx, &s.at(), &awaited(connection))?;
        }
        Ok(())
    })
}
fn go_without(tx: &mut Tx, mut o: Stopped, why: &str) -> Result<(), Fault> {
    let (open, id) = (o.open(tx)?, awaited(&o.connection));
    o.untell(tx)?;
    (o.without, o.waits) = (true, BTreeSet::new());
    tx.put(&o)?;
    let text =
        format!("This service cannot be used now. {why} Go on without it, and say in your report what is left undone.");
    for s in open {
        for _ in 0..waits(&s, &id) {
            let h = Heard { id: id.clone(), text: text.clone(), failed: true, aside: 0, spent: 0, stop: false };
            work::heard(tx, &s.at(), h)?;
        }
    }
    Ok(())
}
/// The service was disconnected.
pub(crate) fn gone(tx: &mut Tx, connection: &str) -> Result<(), Fault> {
    let Some(o) = tx.get::<Stopped>(&connection.to_owned())? else { return Ok(()) };
    go_without(tx, o, "It was disconnected.")?;
    match tx.get::<Stopped>(&connection.to_owned())? {
        Some(o) => tx.remove(&o),
        None => Ok(()),
    }
}

/// The service that something in this step waits for.
pub(crate) fn waited_for(v: &View, s: &Session) -> Result<Option<Stopped>, Fault> {
    let id = s.wanted.iter().filter(|w| w.result.is_none()).find_map(|w| w.awaits.as_deref()?.strip_prefix("service:"));
    v.as_system("whether they may see it is decided by the caller", |v| {
        id.map_or(Ok(None), |id| v.get::<Stopped>(&id.to_owned()))
    })
}
/// Why it cannot be used, since when, and how much waits for that.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ServiceStops")]
pub struct Stops {
    pub cause: Cause,
    pub since: u64,
    /// The agents whose work waits for it.
    pub agents: Vec<String>,
    /// How many of their tasks wait.
    pub tasks: u64,
    /// Someone said that agents should go on without it, until it is right again.
    pub without: bool,
    #[serde(skip)]
    pub told: bool,
}
/// How it stands with a connection, for whoever manages it. Nothing if it is right.
pub fn stops(v: &View, connection: &str) -> Result<Option<Stops>, Fault> {
    if v.level(&connections::place(connection))? < Level::Manage {
        return Ok(None);
    }
    v.as_system("they manage it, and hear only which agents wait", |v| {
        let Some(o) = v.get::<Stopped>(&connection.to_owned())? else { return Ok(None) };
        let open = o.open(v)?;
        let agents: BTreeSet<String> = open.iter().map(|s| s.agent.clone()).collect();
        Ok(Some(Stops {
            cause: o.cause,
            since: o.since,
            agents: agents.into_iter().collect(),
            tasks: open.len() as u64,
            without: o.without,
            told: o.told,
        }))
    })
}
/// All services that whoever asks manages, and for which work waits.
pub fn known(v: &View) -> Result<Vec<(Connection, Stops)>, Fault> {
    let stopped =
        v.as_system("only which ones, and each is checked next", |v| v.list::<Stopped>(&(), None, usize::MAX))?;
    let mut all = Vec::new();
    for o in stopped.items {
        if let Some(s) = stops(v, &o.connection)?.filter(|s| s.told && s.tasks > 0)
            && let Some(c) = v.get::<Connection>(&o.connection)?
        {
            all.push((c, s));
        }
    }
    all.sort_by_key(|(_, s)| s.since);
    Ok(all)
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StoppedConnection")]
pub struct Which {
    pub connection: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StoppedTasks")]
pub struct Tasks {
    /// How many tasks waited for it.
    pub tasks: u64,
}
fn managed(tx: &mut Tx, id: &str) -> Result<(Stopped, u64), Fault> {
    if tx.actor().run.is_some() {
        return Err(Fault::refuse(RefusalCode::Forbidden, "A run cannot decide this. Ask a person to do it."));
    }
    if tx.get::<Connection>(&id.to_owned())?.is_none() {
        return Err(Fault::not_found("such connection"));
    }
    tx.require(&connections::place(id), Level::Manage)?;
    tx.as_system("they manage the connection", |v| {
        let o = v.get::<Stopped>(&id.to_owned())?.filter(|o| !o.without);
        let o = o.ok_or_else(|| Fault::conflict("No work waits for this service, so there is nothing to do."))?;
        let tasks = o.open(v)?.len() as u64;
        Ok((o, tasks))
    })
}
operation!(TryAgain: Which => Tasks, "connections.try_again", "Try it now", "Lets one of the tasks that wait for a connected service try it now. If it works, all of them go on.");
impl Command for TryAgain {
    fn run(tx: &mut Tx, i: Which) -> Result<Tasks, Fault> {
        let (o, tasks) = managed(tx, &i.connection)?;
        tx.as_system("whether they may was decided above", |tx| {
            let open = o.open(tx)?;
            tries(tx, &o, &open)
        })?;
        Ok(Tasks { tasks })
    }
}
operation!(GoWithout: Which => Tasks, "connections.go_without", "Go on without it", "Tells the agents that wait for a connected service to go on without it, and to say what they left undone. Until it works again, agents that want something there hear at once that it does not.");
impl Command for GoWithout {
    fn run(tx: &mut Tx, i: Which) -> Result<Tasks, Fault> {
        let (o, tasks) = managed(tx, &i.connection)?;
        tx.as_system("whether they may was decided above", |tx| {
            go_without(tx, o, "A person said not to wait for it.")
        })?;
        Ok(Tasks { tasks })
    }
}
