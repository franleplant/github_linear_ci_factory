//! Machines that agents work on (FAC-3, FAC-15). An agent thinks on the server. When it first wants
//! something done on a machine, its running step is offered to the runners, and the one that takes
//! it does one errand after another until the step ends. An agent that never asks costs no machine.
//!
//! Whoever thinks for the step calls [`ask`], hears `step.errand` when something came of it, and
//! reads that with [`came`]. When a machine is lost, the attempt ends as it does for a command, and
//! a new one begins with an empty machine.

use crate::engine::{Attempt, Doing, Unoffered};
use crate::model::*;
use crate::ops::operation;
use crate::runners::{SignedIn, WHY, who};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Next>().command::<Did>()
}

/// Something to be done on the machine of a step. Paths are inside the step's folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "MachineErrand")]
pub enum What {
    Run {
        command: String,
        /// When it is ended if it still runs.
        seconds: u64,
    },
    /// A file, some of its lines, a picture, or the names in a folder.
    Read {
        path: String,
        /// The first line, counted from 1.
        from: u64,
        lines: u64,
    },
    /// The lines that contain a text.
    Search {
        text: String,
        /// Only in files that this pattern names.
        files: String,
    },
    Write {
        path: String,
        text: String,
    },
    /// Puts `new` where `old` is. `old` has to be there exactly once, unless `all` is set.
    Edit {
        path: String,
        old: String,
        new: String,
        all: bool,
    },
    /// Uses a browser, and looks at the page after the last step.
    Browse {
        steps: Vec<Browsing>,
        /// Where the picture is also kept, for evidence.
        save: Option<String>,
    },
    /// An agent program that does the whole task by itself, and asks its model through the machine.
    Program {
        /// The shell command that starts it.
        command: String,
        task: String,
        /// How it is to work, before its task.
        system: String,
        model: String,
        seconds: u64,
    },
}
/// One thing done in a browser.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineBrowsing")]
pub struct Browsing {
    #[serde(rename = "do")]
    pub act: Act,
    /// Such as the address, or the name of what is clicked.
    #[serde(default)]
    pub on: String,
    /// What is typed or chosen.
    #[serde(default)]
    pub text: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "MachineBrowserAct")]
pub enum Act {
    /// Opens an address.
    Go,
    Click,
    /// Types into a field, or chooses in a list.
    Type,
    /// Presses a key, such as `Enter`.
    Press,
    /// Waits until the page shows a text.
    Wait,
    /// `up`, `down`, `top` or `bottom`.
    Scroll,
    /// Makes the window another size, such as `390x844`.
    Size,
}
/// A picture that a machine made, for a model that can see.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Picture {
    /// `image/png`, `image/jpeg`, `image/gif` or `image/webp`.
    pub media: String,
    /// In base 64.
    pub data: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Came {
    pub text: String,
    pub failed: bool,
    pub picture: Option<Picture>,
}

/// Who works on the machine, and what it is like.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lent {
    pub member: String,
    /// What Git calls it as an author.
    pub name: String,
    /// What this member is limited to. Programs on the machine act within it too.
    pub caps: Caps,
    /// Used if the step names none.
    pub image: Option<String>,
    /// At least this large.
    pub size: crate::definition::Size,
}
/// How a step ended whose machine still has files to keep.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Closing {
    pub ok: bool,
    pub output: Value,
    pub note: String,
}

/// What a step and its machine say to each other. It can hold what the agent read, so nobody can
/// read it. People see it in the agent's record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Desk {
    pub run: String,
    pub at: u64,
    pub item: u64,
    pub lent: Lent,
    /// The number of the latest errand, and what it is.
    pub number: u64,
    pub what: What,
    /// What came of it, once something did.
    pub came: Option<Came>,
    /// How many were done on the machine it has now.
    pub done_here: u64,
    /// It had another machine before.
    pub had_one: bool,
    pub closing: Option<Closing>,
    /// The door through which a person is at this machine (FAC-7).
    #[serde(default)]
    pub taken: Option<String>,
    /// In a workbench that an agent opened: the attempt in the agent's run that wants this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wanted_by: Option<Attempt>,
}
impl Record for Desk {
    const TABLE: &'static str = "run_desk";
    type Key = (String, u64, u64);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.at, self.item)
    }
    fn scope(&self) -> Scope {
        Scope("desks".into())
    }
}
pub(crate) fn desk(v: &View, s: &StepRun) -> Result<Option<Desk>, Fault> {
    if s.kind != crate::definition::Kind::Agent {
        return Ok(None);
    }
    v.get::<Desk>(&(s.run.clone(), s.at, s.item))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Asked {
    /// `step.errand` with this number says when something came of it.
    Number(u64),
    /// This budget cannot cover a machine.
    Short(String),
    /// The attempt is over.
    Over,
}

/// Wants something done on the machine of this step, which is given one if it has none. There is
/// one errand at a time.
pub fn ask(tx: &mut Tx, a: &Attempt, lent: Lent, what: What) -> Result<Asked, Fault> {
    let mut doing = Doing::load(tx, &a.run)?;
    let Some(i) = doing.live(a) else { return Ok(Asked::Over) };
    let old = desk(tx, &doing.steps[i])?;
    let has = doing.steps[i].hold.is_some();
    let mut nobody = None;
    if !has {
        let more = tx.added_by(&lent.member)?;
        let budgets = std::iter::once(&lent.member).chain(&more).map(|a| format!("agent:{a}")).collect();
        match doing.offer_running(tx, i, lent.size, budgets)? {
            Ok(()) => {}
            Err(Unoffered::Short(short)) => return Ok(Asked::Short(short)),
            Err(Unoffered::Nobody(why)) => nobody = Some(why),
        }
    }
    let number = old.as_ref().map_or(0, |d| d.number) + 1;
    let d = Desk {
        run: a.run.clone(),
        at: a.at,
        item: a.item,
        lent,
        number,
        what,
        came: nobody.map(|text| Came { text, failed: true, picture: None }),
        done_here: old.as_ref().filter(|_| has).map_or(0, |d| d.done_here),
        had_one: old.as_ref().is_some_and(|d| d.had_one || d.done_here > 0),
        closing: None,
        taken: old.and_then(|d| d.taken),
        wanted_by: None,
    };
    // The agent hears it at once, and can go on without a machine.
    if d.came.is_some() {
        tell(tx, a, &d)?
    } else {
        tx.put(&d)?
    }
    doing.save(tx)?;
    Ok(Asked::Number(number))
}
/// What is set aside for a machine that this step has as long as it may work.
pub fn costs(v: &View, a: &Attempt, lent: &Lent) -> Result<u64, Fault> {
    let doing = Doing::load(v, &a.run)?;
    let Some(i) = doing.live(a) else { return Ok(0) };
    let step = doing.step(i)?;
    Ok(rules::budget::cost(step.millis(), step.size.max(lent.size).per_minute()))
}
/// Whether a person is at the machine of this step.
pub fn is_taken(v: &View, a: &Attempt) -> Result<bool, Fault> {
    Ok(v.get::<Desk>(&(a.run.clone(), a.at, a.item))?.is_some_and(|d| d.taken.is_some()))
}
/// What came of an errand.
pub fn came(v: &View, a: &Attempt, number: u64) -> Result<Option<Came>, Fault> {
    let d = v.get::<Desk>(&(a.run.clone(), a.at, a.item))?.filter(|d| d.number == number);
    match d.and_then(|d| d.came) {
        Some(c) => Ok(Some(c)),
        None => crate::lodging::came(v, a, number),
    }
}
/// Says to whoever wants it that something came of an errand.
pub(crate) fn tell(tx: &mut Tx, a: &Attempt, d: &Desk) -> Result<(), Fault> {
    tx.put(d)?;
    let a = d.wanted_by.as_ref().unwrap_or(a);
    let place = tx.get::<Run>(&a.run)?.map_or_else(|| d.scope(), |r| r.place);
    let Attempt { run, at, item, attempt } = a.clone();
    tx.emit(&place, &run_subject(&a.run), &Errand { run, at, item, attempt, number: d.number })
}

/// The machine is gone, or could not be prepared, and the step goes on without it.
pub(crate) fn gone(tx: &mut Tx, doing: &mut Doing, i: usize, a: &Attempt, why: &str) -> Result<(), Fault> {
    let Some(mut d) = desk(tx, &doing.steps[i])? else { return Ok(()) };
    // It held still for a pause. The agent begins on another one when its run goes on.
    if doing.steps[i].stood.is_some() && doing.acts(a).is_none() {
        return doing.lets_go(tx, |s| (s.at, s.item) == (a.at, a.item));
    }
    doing.leave_machine(tx, i)?;
    (d.had_one, d.done_here) = (d.had_one || d.done_here > 0, 0);
    if d.came.is_none() {
        d.came = Some(Came { text: why.into(), failed: true, picture: None });
        return tell(tx, a, &d);
    }
    tx.put(&d)
}

operation!(Next: NextIn => NextOut, "machines.errand", "Next errand", "For the runner program: what the agent of a step it holds wants done next.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineErrandIn")]
pub struct NextIn {
    #[serde(flatten)]
    pub machine: SignedIn,
    pub attempt: Attempt,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineErrandOut")]
pub struct NextOut {
    /// Nothing for now if absent. Ask again soon.
    pub errand: Option<Numbered>,
    /// The agent is done. Keep what the step keeps, and finish it.
    pub done: bool,
    /// A person took the machine over. Let them in until this is false.
    #[serde(default)]
    pub taken: bool,
    /// The run is paused. Hold everything in the step still, with its files, until this is false.
    #[serde(default)]
    pub still: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineErrandNumbered")]
pub struct Numbered {
    pub number: u64,
    pub what: What,
}
impl Query for Next {
    fn run(v: &View, i: NextIn) -> Result<NextOut, Fault> {
        v.as_system(WHY, |v| {
            let Some((doing, d)) = held(v, &i.machine, &i.attempt)? else {
                return Ok(NextOut { errand: None, done: false, taken: false, still: false });
            };
            let rests = doing.acts(&i.attempt).is_none();
            let (done, taken) = (d.closing.is_some(), d.taken.is_some());
            let errand = d.came.is_none().then_some(Numbered { number: d.number, what: d.what });
            // What the agent asked for before somebody took over waits for them.
            // Whoever is at the machine of a paused run could do nothing there if it held still.
            let still = rests && !done && !taken;
            Ok(NextOut { errand: errand.filter(|_| !done && !taken && !rests), done, taken: taken && !done, still })
        })
    }
}
/// Refuses unless this machine works on that step for an agent. Call it as the system.
pub fn holds(v: &View, m: &SignedIn, a: &Attempt) -> Result<(), Fault> {
    held(v, m, a)?.map(drop).ok_or_else(|| Fault::conflict("Nothing is wanted in this step."))
}
fn held(v: &View, m: &SignedIn, a: &Attempt) -> Result<Option<(Doing, Desk)>, Fault> {
    let m = who(v, m)?;
    let over = || Fault::conflict("This step is no longer yours.");
    let doing = Doing::named(v, a)?;
    let s = doing.live(a).map(|i| &doing.steps[i]).ok_or_else(over)?;
    if s.hold.as_ref().is_none_or(|h| h.runner != m.id) {
        return Err(over());
    }
    // In a workbench, nothing is wanted until its agent asks for something.
    if crate::lodging::is_behind(&doing.run) {
        let d = v.get::<Desk>(&(a.run.clone(), a.at, a.item))?;
        return Ok(d.map(|d| (doing, d)));
    }
    let d = desk(v, s)?.ok_or_else(over)?;
    Ok(Some((doing, d)))
}

operation!(Did: DidIn => DidOut, "machines.errand_done", "Errand done", "For the runner program: what came of something an agent wanted done.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineErrandDoneIn")]
pub struct DidIn {
    #[serde(flatten)]
    pub machine: SignedIn,
    pub attempt: Attempt,
    pub number: u64,
    pub text: String,
    #[serde(default)]
    pub failed: bool,
    #[serde(default)]
    pub picture: Option<Picture>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineErrandDone")]
pub struct DidOut {
    /// False if nobody waits for this answer any more.
    pub counted: bool,
}
/// The most text and the largest picture that is taken.
pub const TEXT: usize = 100_000;
pub const PICTURE: usize = 5_000_000;
impl Command for Did {
    fn run(tx: &mut Tx, i: DidIn) -> Result<DidOut, Fault> {
        tx.as_system(WHY, |tx| {
            let Some((doing, mut d)) = held(tx, &i.machine, &i.attempt)? else {
                return Ok(DidOut { counted: false });
            };
            if i.text.len() > TEXT || i.picture.as_ref().is_some_and(|p| p.data.len() > PICTURE) {
                return Err(Fault::invalid("This is more than can be shown to an agent. Send less of it."));
            }
            if d.number != i.number || d.came.is_some() {
                return Ok(DidOut { counted: false });
            }
            let at = doing.live(&i.attempt).ok_or_else(|| Fault::Broken("a held step is not there".into()))?;
            let mut text = crate::secrets::hidden(tx, &doing, at, &i.text)?;
            if d.had_one && d.done_here == 0 {
                text += "\n(This is a new machine. Whatever was on the one before and was not pushed is gone.)";
            }
            d.done_here += 1;
            if let Some(a) = &d.wanted_by {
                crate::lodging::learns(tx, &a.run, &i.attempt.run)?;
            }
            d.came = Some(Came { text, failed: i.failed, picture: i.picture });
            tell(tx, &i.attempt, &d)?;
            Ok(DidOut { counted: true })
        })
    }
}
