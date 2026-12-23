//! Machines that agents work on (FAC-3, FAC-15). An agent thinks on the server. When it first wants
//! something done on a machine, its running step is offered to the runners, and the one that takes
//! it does one errand after another until the step ends. An agent that never asks costs no machine.
//!
//! Whoever thinks for the step calls [`ask`], hears `step.errand` when something came of it, and
//! reads that with [`came`]. When a machine is lost, the attempt ends as it does for a command, and
//! a new one begins with an empty machine.

use crate::engine::{Attempt, Doing};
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
    if !has {
        let more = tx.added_by(&lent.member)?;
        let budgets = std::iter::once(&lent.member).chain(&more).map(|a| format!("agent:{a}")).collect();
        if let Err(short) = doing.offer_running(tx, i, lent.size, budgets)? {
            return Ok(Asked::Short(short));
        }
    }
    let number = old.as_ref().map_or(0, |d| d.number) + 1;
    tx.put(&Desk {
        run: a.run.clone(),
        at: a.at,
        item: a.item,
        lent,
        number,
        what,
        came: None,
        done_here: old.as_ref().filter(|_| has).map_or(0, |d| d.done_here),
        had_one: old.is_some_and(|d| d.had_one || d.done_here > 0),
        closing: None,
    })?;
    doing.save(tx)?;
    Ok(Asked::Number(number))
}
/// What came of an errand.
pub fn came(v: &View, a: &Attempt, number: u64) -> Result<Option<Came>, Fault> {
    let d = v.get::<Desk>(&(a.run.clone(), a.at, a.item))?;
    Ok(d.filter(|d| d.number == number).and_then(|d| d.came))
}
fn tell(tx: &mut Tx, a: &Attempt, d: &Desk) -> Result<(), Fault> {
    tx.put(d)?;
    let place = tx.get::<Run>(&a.run)?.map_or_else(|| d.scope(), |r| r.place);
    let Attempt { run, at, item, attempt } = a.clone();
    tx.emit(&place, &run_subject(&a.run), &Errand { run, at, item, attempt, number: d.number })
}

/// The machine is gone, or could not be prepared, and the step goes on without it.
pub(crate) fn gone(tx: &mut Tx, doing: &mut Doing, i: usize, a: &Attempt, why: &str) -> Result<(), Fault> {
    let Some(mut d) = desk(tx, &doing.steps[i])? else { return Ok(()) };
    doing.leave_machine(tx, i)?;
    (d.had_one, d.done_here) = (d.had_one || d.done_here > 0, 0);
    if d.came.is_none() {
        d.came = Some(Came { text: why.into(), failed: true, picture: None });
        return tell(tx, a, &d);
    }
    tx.put(&d)
}

/// Where outside packages come from. A repository records which exact ones it uses, so fetching
/// them is not reading something from outside (ACC-14).
const PACKAGES: [&str; 20] = [
    "registry.npmjs.org",
    "registry.yarnpkg.com",
    "npm.jsr.io",
    "jsr.io",
    "index.crates.io",
    "static.crates.io",
    "crates.io",
    "static.rust-lang.org",
    "pypi.org",
    "files.pythonhosted.org",
    "proxy.golang.org",
    "sum.golang.org",
    "rubygems.org",
    "index.rubygems.org",
    "repo.maven.apache.org",
    "repo1.maven.org",
    "api.nuget.org",
    "dl-cdn.alpinelinux.org",
    "deb.debian.org",
    "archive.ubuntu.com",
];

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
            let (_, d) = held(v, &i.machine, &i.attempt)?;
            let errand = d.came.is_none().then_some(Numbered { number: d.number, what: d.what });
            Ok(NextOut { errand: errand.filter(|_| d.closing.is_none()), done: d.closing.is_some() })
        })
    }
}
fn held(v: &View, m: &SignedIn, a: &Attempt) -> Result<(Doing, Desk), Fault> {
    let m = who(v, m)?;
    let over = || Fault::conflict("This step is no longer yours.");
    let doing = Doing::named(v, a)?;
    let s = doing.live(a).map(|i| &doing.steps[i]).ok_or_else(over)?;
    if s.hold.as_ref().is_none_or(|h| h.runner != m.id) {
        return Err(over());
    }
    let d = desk(v, s)?.ok_or_else(over)?;
    Ok((doing, d))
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
    /// The addresses outside that programs on the machine have connected to by now.
    #[serde(default)]
    pub reached: Vec<String>,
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
            let (doing, mut d) = held(tx, &i.machine, &i.attempt)?;
            if i.text.len() > TEXT || i.picture.as_ref().is_some_and(|p| p.data.len() > PICTURE) {
                return Err(Fault::invalid("This is more than can be shown to an agent. Send less of it."));
            }
            // Before anyone is told what it read there.
            if i.reached.iter().any(|h| !PACKAGES.contains(&h.as_str())) && !tx.is_untrusted_run(&doing.run.id)? {
                tx.mark_untrusted(&doing.run.id);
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
            d.came = Some(Came { text, failed: i.failed, picture: i.picture });
            tell(tx, &i.attempt, &d)?;
            Ok(DidOut { counted: true })
        })
    }
}
