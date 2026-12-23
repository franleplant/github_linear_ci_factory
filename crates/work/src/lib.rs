//! Work that takes longer than a request (MCP-12). The operation that starts it answers at once
//! with a [`Work`], which can be followed, says how far it is, and can be cancelled.
//!
//! An area calls [`start`], does a part at a time from a timer, and reports with [`advance`],
//! which says whether to go on. Runs of workflows and agents have a page of their own and do not
//! need this.

use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub fn register(r: Registry) -> Registry {
    r.query::<Get>().query::<List>().command::<Cancel>().event::<Started>().event::<Ended>()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WorkState")]
pub enum State {
    Going,
    Finished,
    Cancelled,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Work {
    pub id: String,
    /// The operation that started it.
    pub operation: String,
    /// What it works on, such as `outgoing_address:k3f9`.
    pub subject: String,
    pub place: Scope,
    /// Who started it.
    pub by: String,
    /// The program that did it for them, if one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// The run it came from, if it came from one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    pub state: State,
    /// How many of `of` are done.
    pub done: u64,
    /// Absent while it is not known.
    pub of: Option<u64>,
    /// Why it failed, and what to do.
    pub problem: Option<String>,
    /// Milliseconds since 1970.
    pub started: u64,
    /// Milliseconds since 1970. Absent while it goes on.
    pub ended: Option<u64>,
}
impl Record for Work {
    const TABLE: &'static str = "work";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("newest", (self.state != State::Going, u64::MAX - self.started))]
    }
}
pub fn subject(id: &str) -> String {
    format!("work:{id}")
}

/// Lengthy work started.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Started {
    pub work: String,
}
impl EventType for Started {
    const KIND: &'static str = "work.started";
    const ABOUT: &'static str = "Something that takes a while was started.";
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Ended {
    pub work: String,
    pub state: State,
}
impl EventType for Ended {
    const KIND: &'static str = "work.ended";
    const ABOUT: &'static str = "Something that takes a while finished, failed or was cancelled.";
}

/// Starts it, for an operation to answer with. Set a timer for the first part yourself.
pub fn start(tx: &mut Tx, operation: &str, on: &str, place: &Scope, of: Option<u64>) -> Result<Work, Fault> {
    let w = Work {
        id: tx.new_id(),
        operation: operation.into(),
        subject: on.into(),
        place: place.clone(),
        by: tx.actor().member.clone(),
        client: tx.actor().client.clone(),
        run: tx.actor().run.clone(),
        state: State::Going,
        done: 0,
        of,
        problem: None,
        started: tx.now(),
        ended: None,
    };
    tx.as_system("whoever was allowed to start it may see how far it is", |tx| tx.put(&w))?;
    tx.emit(place, &subject(&w.id), &Started { work: w.id.clone() })?;
    Ok(w)
}

/// Whether it is still to be done. Ask before each part.
pub fn goes_on(v: &View, id: &str) -> Result<bool, Fault> {
    Ok(v.get::<Work>(&id.to_owned())?.is_some_and(|w| w.state == State::Going))
}
/// Counts what was just done. Follow it with [`end`] when that was all.
pub fn advance(tx: &mut Tx, id: &str, by: u64) -> Result<(), Fault> {
    let Some(mut w) = tx.get::<Work>(&id.to_owned())? else { return Ok(()) };
    w.done += by;
    tx.put(&w)
}
/// Ends it, with what went wrong if something did. Work that ended before stays as it was.
pub fn end(tx: &mut Tx, id: &str, problem: Option<String>) -> Result<(), Fault> {
    let Some(w) = tx.get::<Work>(&id.to_owned())? else { return Ok(()) };
    let state = if problem.is_some() { State::Failed } else { State::Finished };
    close(tx, w, state, problem).map(drop)
}
fn close(tx: &mut Tx, mut w: Work, state: State, problem: Option<String>) -> Result<Work, Fault> {
    if w.state == State::Going {
        (w.state, w.problem, w.ended) = (state, problem, Some(tx.now()));
        tx.put(&w)?;
        tx.emit(&w.place, &subject(&w.id), &Ended { work: w.id.clone(), state })?;
    }
    Ok(w)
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

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Which {
    pub work: String,
}
fn find(v: &View, i: &Which) -> Result<Work, Fault> {
    v.get::<Work>(&i.work)?.ok_or_else(|| Fault::not_found("such work"))
}

operation!(Get: Which => Work, "work.get", "Lengthy work", "How far something is that takes a while: what is done, whether it goes on, and why it stopped if it failed.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<Work, Fault> {
        find(v, &i)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// The `next` value of the page before.
    #[serde(default)]
    pub after: Option<String>,
}
operation!(List: ListIn => Page<Work>, "work.list", "All lengthy work", "What takes a while and was started in places you can see. What still goes on comes first, then the newest.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Work>, Fault> {
        v.by::<Work>("newest", &(), i.after.as_deref(), 50)
    }
}

operation!(Cancel: Which => Work, "work.cancel", "Cancel lengthy work", "Stops something that takes a while. What it has done already stays done.");
impl Command for Cancel {
    fn run(tx: &mut Tx, i: Which) -> Result<Work, Fault> {
        let w = find(tx, &i)?;
        if w.by != tx.actor().member {
            tx.require(&w.place, Level::Manage)?;
        }
        if w.state != State::Going {
            return Err(Fault::conflict("This has already ended."));
        }
        tx.as_system("whoever started it may stop it", |tx| close(tx, w, State::Cancelled, None))
    }
}
