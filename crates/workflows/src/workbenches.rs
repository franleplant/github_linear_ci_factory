//! Places to work (CI-20): a running environment on a branch, with the repository's dependencies
//! ready, for one person. It is a door like a preview or a terminal, and a run keeps it open.
//!
//! An agent can open one too, as a part of the run it works in: see [`crate::lodging`].
//!
//! What it is like is the step with `workbench` of a workflow of the repository. If there is none,
//! the first who opens one gets one made from the files of the repository, as for its first checks.
//!
//! While it is open, its machine sends what is not pushed whenever that changes. So it can stop at any
//! time, and what was kept is there when it is opened again, until its days are over.

use crate::definition::{Definition, Step};
use crate::doors::{self, Behind, Door, DoorKind, DoorState};
use crate::engine::{self, Start, version};
use crate::in_code::Repositories;
use crate::lodging;
use crate::model::*;
use crate::ops::{Done, operation};
use files::File;
use files::store::Kept;
use kernel::op::RefusalCode;
use kernel::tx::Page;
use kernel::*;
use rules::workbenches::{Ends, Moves, Stays, Times, ends};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Rings when what a closed one kept has reached its age.
const FORGET: &str = "workflows.workbenches";
/// Rings when one that has to stop took too long.
const LATE: &str = "workflows.workbench_late";
const MINUTE: u64 = 60_000;
const DAY: u64 = 86_400_000;
/// How long a machine has to send what is not pushed, once it has to stop.
const PARTING: u64 = 5 * MINUTE;
/// How often it is written down that somebody uses one.
const NOTED: u64 = MINUTE;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<List>().command::<Open>().command::<Forget>().timer(FORGET, on_forget).timer(LATE, on_late)
}

/// What makes a door a workbench.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Workbench {
    /// It stops when nobody used it for so many minutes.
    pub idle: u64,
    /// What is not pushed is kept for so many days after it stopped.
    pub keep: u64,
    /// When somebody last typed, or something was last shown.
    pub used_at: u64,
    /// In words, why it is stopping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopping: Option<String>,
    /// When its machine last sent what is not pushed. Absent if there never was any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_at: Option<u64>,
    /// Until when that is kept, once it has stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_until: Option<u64>,
    /// It worked with something from outside that nobody accepted, and so does whatever goes on
    /// from there. Then it cannot push.
    #[serde(default)]
    pub untrusted: bool,
    /// The names of the secrets that it was given when it started, which whoever opened it can read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secrets: Vec<String>,
    /// The agent who opened it closed it, and works on its own machine again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left: bool,
    /// Whoever opened it can read the code and not change it. So nothing can be pushed from it, and what is
    /// made there counts as coming from outside.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reads_only: bool,
}

/// Where the bytes are of what a workbench has that is not pushed. Nobody can read the place it is in,
/// because only whoever opened the workbench may see it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Unpushed {
    door: String,
    file: String,
}
fn hidden() -> Scope {
    Scope("workbenches".into())
}
impl Record for Unpushed {
    const TABLE: &'static str = "workbench_unpushed";
    type Key = String;
    fn key(&self) -> String {
        self.door.clone()
    }
    fn scope(&self) -> Scope {
        hidden()
    }
}
/// The file with what a workbench had that was not pushed.
pub(crate) fn unpushed(v: &View, door: &str) -> Result<Option<String>, Fault> {
    Ok(v.get::<Unpushed>(&door.to_owned())?.map(|u| u.file))
}

/// What a workbench had that was not pushed, for whoever opened it. They can look at it outside, where
/// none of the programs of the workbench run, and push it from there. Gives a name for it.
pub fn take_out(v: &View, id: &str) -> Result<(String, File), Fault> {
    let d = doors::load(v, id)?;
    if d.workbench.is_none() {
        return Err(Fault::not_found("such workbench"));
    }
    may_enter(v, &d)?;
    let nothing = || Fault::not_found("work that was not pushed from it");
    v.as_system("it is theirs, as decided above", |v| {
        let file = unpushed(v, &d.id)?.ok_or_else(nothing)?;
        let f = v.get::<File>(&file)?.ok_or_else(nothing)?;
        Ok((format!("{}.bundle", d.branch.unwrap_or_default().replace('/', "-")), f))
    })
}

/// The key of a workbench can read its repository and push to it, whatever else its opener may do.
/// What it may move there is in [`may_move`].
pub(crate) fn caps(v: &View, place: &Scope) -> Caps {
    let reads = v.registry().ops.iter().filter(|(_, o)| o.is_query()).map(|(name, _)| (*name).to_owned());
    let operations = reads.chain(["code.receive", "code.push"].map(str::to_owned)).collect();
    Caps { elsewhere: Level::None, places: [(place.clone(), Level::Write)].into(), operations: Some(operations) }
}
/// The workbench that whoever asks works in, if they do.
pub(crate) fn at_work(v: &View, who: &Actor) -> Result<Option<Door>, Fault> {
    let Some(run) = &who.run else { return Ok(None) };
    v.as_system("where someone works decides what they may do there", |v| {
        let run = v.get::<Run>(run)?;
        let behind = run.and_then(|r| r.behind).filter(|b| b.kind == DoorKind::Workbench);
        behind.map(|b| doors::load(v, &b.door)).transpose()
    })
}
/// Refuses what a workbench may not move in a repository. `name` is the whole name of a branch or tag.
pub fn may_move(v: &View, repo: &Scope, name: &str) -> Result<(), Fault> {
    let Some(d) = at_work(v, v.actor())? else { return Ok(()) };
    let own = d.branch.as_deref().unwrap_or_default();
    let what = match name.strip_prefix("refs/heads/") {
        Some(b) if b == own && *repo == d.place => Moves::ItsBranch,
        _ => Moves::Other,
    };
    let why = match rules::workbenches::may_move(what, v.level(repo)?, v.in_untrusted_run()) {
        Ok(()) => return Ok(()),
        Err(Stays::Untrusted) => {
            "This workbench worked with something from outside that nobody accepted, so it cannot push.".into()
        }
        Err(Stays::NotItsBranch) => format!(
            "This workbench can push only to its own branch, {own}. For another branch, open a workbench there."
        ),
        Err(Stays::NoAccess) => "You cannot change this repository any more. Ask someone who manages it.".into(),
    };
    Err(Fault::refuse(RefusalCode::Forbidden, why))
}
/// Whether whoever asks works in a workbench that has seen nothing from outside so far. Then it is not
/// shown what others brought from there, so that it can go on pushing.
pub fn stays_clean(v: &View) -> Result<bool, Fault> {
    Ok(at_work(v, v.actor())?.is_some() && !v.in_untrusted_run())
}
/// Its step as a command, which is what machines know.
pub(crate) fn as_command(s: &mut Step) {
    s.workbench = None;
    s.run = Some(String::new());
}

/// The workflow that says what workbenches of a repository are like, and where in it.
pub(crate) fn settings(v: &View, place: &Scope) -> Result<Option<(Workflow, Definition, u64)>, Fault> {
    for w in v.by::<Workflow>("place", &(&place.0,), None, usize::MAX)?.items {
        if w.status == Status::Removed || w.version == 0 {
            continue;
        }
        let d = version(v, &w.id, w.version)?.definition;
        if let Some(at) = (0..).zip(&d.steps).find(|(_, s)| s.workbench.is_some()).map(|(at, _)| at) {
            return Ok(Some((w, d, at)));
        }
    }
    Ok(None)
}
/// Makes that workflow, as the files of the repository say.
fn make(tx: &mut Tx, repo: &str, commit: &str) -> Result<(), Fault> {
    let code = tx.service::<Repositories>()?.0.clone();
    let text = crate::quick::workbench(tx, code.as_ref(), repo, commit)?;
    let input = crate::ops::SaveIn { workflow: None, place: Some(Scope::repo(repo)), text, on: true };
    tx.as_system("a repository's workbenches are described once", |tx| crate::ops::Save::run(tx, input)).map(|_| ())
}

/// Whether someone with this level may open one in a repository, or work in one there.
pub(crate) fn may_open(v: &View, place: &Scope, level: Level) -> Result<bool, Fault> {
    Ok(rules::workbenches::may_open(level, v.policy(place)?.readers_open_workbenches()))
}
fn person(v: &View) -> Result<(), Fault> {
    let me = v.actor();
    let person = v.get::<Member>(&me.member)?.is_some_and(|m| m.kind == MemberKind::Person);
    if !person || me.run.is_some() {
        let why = "Only a person can open a workbench, or an agent in a run in Plumbline.";
        return Err(Fault::refuse(RefusalCode::NeedsPerson, why));
    }
    Ok(())
}
/// Only whoever opened a workbench gets into it, because it acts for them.
pub(crate) fn may_enter(v: &View, d: &Door) -> Result<(), Fault> {
    v.require(&d.place, Level::Read)?;
    let me = v.actor();
    if me.member != d.opened_by.member || me.run.is_some() || d.opened_by.run.is_some() {
        return Err(Fault::refuse(
            RefusalCode::Forbidden,
            "Only whoever opened a workbench gets into it. Open one of your own.",
        ));
    }
    Ok(())
}
/// Whoever opened it can stop it and remove it, and so can whoever manages the repository.
pub(crate) fn may_end(v: &View, d: &Door) -> Result<(), Fault> {
    if v.actor().member == d.opened_by.member && v.actor().run.is_some() == d.opened_by.run.is_some() {
        return v.require(&d.place, Level::Read).map(|_| ());
    }
    v.require(&d.place, Level::Manage).map(|_| ())
}

operation!(Open: OpenIn => Door, "workbenches.open", "Open workbench", "Opens a running environment on a branch for you, with the repository's dependencies ready and a terminal. If you had one on that branch, it goes on with what you had not pushed. If you are an agent, your tools for commands and files work in it from then on, in /work, until you close it with previews.close or your run ends.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkbenchOpenIn")]
pub struct OpenIn {
    pub repo: String,
    /// The default branch if left out.
    #[serde(default)]
    pub branch: Option<String>,
}
impl Command for Open {
    fn run(tx: &mut Tx, i: OpenIn) -> Result<Door, Fault> {
        let place = Scope::repo(&i.repo);
        tx.require(&place, Level::Read)?;
        let agent = lodging::is_agent_at_work(tx)?;
        if !agent {
            person(tx)?;
        }
        let level = tx.level(&place)?;
        if !may_open(tx, &place, level)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "A workbench takes write access to the repository, or a policy that lets people who can read it open one. Ask someone who manages it.",
            ));
        }
        let code = tx.service::<Repositories>()?.0.clone();
        let (branch, _) = code.branch(tx, &i.repo, i.branch.as_deref())?;
        let Some(commit) = code.tip(tx, &i.repo, &branch)? else {
            return Err(Fault::not_found("such branch with a commit on it"));
        };
        if settings(tx, &place)?.is_none() {
            // Whoever makes it limits what everyone's workbenches here can do (CODE-18).
            if agent || level < Level::Write {
                return Err(Fault::conflict(
                    "Nothing says yet what workbenches of this repository are like. A person who can change it has to open one first. If you are an agent, use the machine that you have until then.",
                ));
            }
            make(tx, &i.repo, &commit)?;
        }
        let me = tx.actor().author();
        let old = tx.by::<Door>("own", &(&me.member, &i.repo, &branch), None, 1)?.items.pop();
        let d = match old {
            Some(d) if d.state != DoorState::Closed && d.opened_by.run != me.run => {
                return Err(Fault::conflict(
                    "You have this workbench open in another run. Use another branch, or wait.",
                ));
            }
            Some(d) if d.state != DoorState::Closed && !d.workbench.as_ref().is_some_and(|w| w.left) => return Ok(d),
            Some(d) if d.state != DoorState::Closed => {
                return Err(Fault::conflict("It is still being closed. Try again in a minute."));
            }
            Some(d) => Door { opened_by: me, ..d },
            None => fresh(tx, &place, &branch, me),
        };
        if agent {
            // Its tools work in one place at a time.
            for other in lodging::of_run(tx, tx.actor())? {
                lodging::leave(tx, other, "Another workbench was opened.")?;
            }
        }
        begin(tx, d, Contents { repo: i.repo, commit }, level < Level::Write)
    }
}
fn fresh(tx: &mut Tx, place: &Scope, branch: &str, by: Author) -> Door {
    Door {
        id: tx.new_id(),
        place: place.clone(),
        kind: DoorKind::Workbench,
        state: DoorState::Starting,
        name: branch.to_owned(),
        note: String::new(),
        from: String::new(),
        at: 0,
        item: 0,
        step: String::new(),
        workflow: String::new(),
        version: 0,
        about: String::new(),
        branch: Some(branch.to_owned()),
        contents: None,
        run: String::new(),
        port: 0,
        opened_by: by,
        created_at: tx.now(),
        created_seq: tx.seq(),
        started_seq: tx.seq(),
        opened_at: None,
        minutes: 0,
        until: None,
        closed_at: None,
        command_first: false,
        each: None,
        workbench: None,
        taken_from: None,
        attempt: None,
    }
}
/// Starts one that is closed, as its repository describes it by now.
fn begin(tx: &mut Tx, mut d: Door, contents: Contents, reads_only: bool) -> Result<Door, Fault> {
    let place = d.place.clone();
    let found = tx.as_system("whoever may open one gets what it is like", |tx| settings(tx, &place))?;
    let Some((w, def, at)) = found else {
        return Err(Fault::conflict("The workflow that describes the workbenches of this repository is gone."));
    };
    if w.status != Status::On {
        return Err(Fault::conflict(format!(
            "Workbenches here are described by the workflow {}, which is not on. Turn it on, or ask someone who manages the repository.",
            w.name
        )));
    }
    // It does no more for anyone than whoever answers for its workflow could.
    let owner = Actor::member(&w.owner, "run");
    if tx.as_system("only whether they still can", |tx| tx.level_for(&owner, &place))? < Level::Write {
        return Err(Fault::conflict(format!(
            "Whoever answers for the workflow {} cannot change this repository any more. Someone who manages the repository can take the workflow over.",
            w.name
        )));
    }
    let step = &def.steps[usize::try_from(at).unwrap_or(0)];
    let asked = step.workbench.clone().unwrap_or_default();
    let before = std::mem::take(&mut d.run);
    let old = d.workbench.take();
    d.workbench = Some(Workbench {
        idle: asked.idle(),
        keep: asked.keep(),
        used_at: tx.now(),
        stopping: None,
        saved_at: old.as_ref().and_then(|w| w.saved_at),
        kept_until: None,
        untrusted: reads_only || old.as_ref().is_some_and(|w| w.untrusted),
        secrets: Vec::new(),
        left: false,
        reads_only,
    });
    (d.workflow, d.version, d.at, d.step) = (w.id.clone(), w.version, at, step.id.clone());
    (d.minutes, d.contents) = (asked.hours() * 60, Some(contents.clone()));
    (d.state, d.started_seq) = (DoorState::Starting, tx.seq());
    (d.opened_at, d.until, d.closed_at) = (None, None, None);
    d.note = String::new();
    let within = lodging::within(tx, &mut d)?;
    let cause = Cause {
        by: if within.is_some() { StartedBy::Workflow } else { StartedBy::Hand },
        event: json!({ "kind": "workbench", "subject": d.subject(), "place": d.place, "data": { "branch": d.branch } }),
        author: Some(d.opened_by.clone()),
        run: d.opened_by.run.clone(),
        repeats: None,
        replays: None,
    };
    let s = Start {
        contents: Some(contents),
        asked_by: Some(d.opened_by.member.clone()),
        untrusted: d.workbench.as_ref().is_some_and(|w| w.untrusted),
        behind: Some(Behind { door: d.id.clone(), kind: d.kind, at }),
        ..Start::new(cause)
    };
    let s = match within {
        Some(o) => o.with(s),
        None => s,
    };
    tx.as_system("allowed above", |tx| {
        // The run finds it when it starts.
        tx.put(&d)?;
        match engine::start(tx, &w, d.version, s)? {
            Ok(r) => {
                // What was not pushed can come from anything that was read when it was last open.
                if !before.is_empty() {
                    tx.has_read_all(&r.id, &before)?;
                }
                d.run = r.id;
                let untrusted = r.untrusted || d.workbench.as_ref().is_some_and(|w| w.untrusted);
                let secrets = crate::entrusted::of(tx, &d, untrusted)?;
                if let Some(w) = d.workbench.as_mut() {
                    w.untrusted = untrusted;
                    w.secrets = secrets.into_iter().map(|s| s.name).collect();
                }
                tx.put(&d)?;
                doors::tell(tx, &d)?;
                Ok(d)
            }
            Err((_, why)) => Err(Fault::conflict(why)),
        }
    })
}
/// Opens one again that is closed, on its branch as it is by now.
pub(crate) fn again(tx: &mut Tx, d: &Door) -> Result<Door, Fault> {
    let repo = d.contents.as_ref().map(|c| c.repo.clone()).unwrap_or_default();
    Open::run(tx, OpenIn { repo, branch: d.branch.clone() })
}

/// Lets its machine send what is not pushed, and then ends it.
pub(crate) fn stop(tx: &mut Tx, mut d: Door, why: &str) -> Result<Door, Fault> {
    match (d.state, d.workbench.as_mut()) {
        (DoorState::Open, Some(w)) => {
            w.stopping = Some(crate::expr::cut(why, 500));
            d.state = DoorState::Stopping;
            tx.put(&d)?;
            doors::tell(tx, &d)?;
            tx.at(LATE, &d.place, json!({ "door": d.id, "run": d.run }), tx.now() + PARTING)?;
            Ok(d)
        }
        (DoorState::Starting, _) => doors::close(tx, d, why),
        _ => Ok(d),
    }
}
fn on_late(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let text = |name: &str| payload[name].as_str().unwrap_or_default().to_owned();
    match tx.get::<Door>(&text("door"))? {
        Some(d) if d.state == DoorState::Stopping && d.run == text("run") => {
            doors::close(tx, d, "Its machine did not answer when it had to stop. What it sent before that is kept.")
                .map(|_| ())
        }
        _ => Ok(()),
    }
}
/// What is noted when one closes, however it came to that.
pub(crate) fn closing(tx: &mut Tx, d: &mut Door) -> Result<(), Fault> {
    let tainted = tx.is_untrusted_run(&d.run)?;
    let Some(w) = d.workbench.as_mut() else { return Ok(()) };
    w.untrusted |= tainted;
    if let Some(why) = w.stopping.take() {
        d.note = why;
    }
    let until = tx.now() + w.keep * DAY;
    w.kept_until = Some(until);
    lodging::ended(tx, d)?;
    tx.at(FORGET, &d.place, json!({ "door": d.id }), until).map(|_| ())
}
fn on_forget(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let Some(d) = tx.get::<Door>(&payload["door"].as_str().unwrap_or_default().to_owned())? else { return Ok(()) };
    let over = d.workbench.as_ref().and_then(|w| w.kept_until).is_some_and(|u| u <= tx.now());
    if d.state == DoorState::Closed && over { gone(tx, &d) } else { Ok(()) }
}
fn gone(tx: &mut Tx, d: &Door) -> Result<(), Fault> {
    if let Some(u) = tx.get::<Unpushed>(&d.id)? {
        files::remove(tx, &u.file)?;
        tx.remove(&u)?;
    }
    tx.emit(&d.place, &d.subject(), &WorkbenchRemoved { workbench: d.id.clone() })?;
    tx.remove(d)
}

/// Its machine says that it still works. Gives whether it has to send what is not pushed and end.
pub(crate) fn beat(tx: &mut Tx, run: &Run, used: bool) -> Result<bool, Fault> {
    let Some(b) = run.behind.as_ref().filter(|b| b.kind == DoorKind::Workbench) else { return Ok(false) };
    let mut d = doors::load(tx, &b.door)?;
    let (now, opened) = (tx.now(), d.opened_at);
    let (Some(w), Some(opened)) = (d.workbench.as_mut(), opened) else { return Ok(false) };
    if d.state != DoorState::Open {
        return Ok(d.state == DoorState::Stopping);
    }
    // How it stands is written down now and then, and somebody uses it now.
    let last = if used { now } else { w.used_at };
    let t = Times { opened, used: last, idle: w.idle * MINUTE, longest: d.minutes * MINUTE };
    let why = match ends(t, now) {
        Some(Ends::Idle) => format!("Nobody used it for {} minutes.", w.idle),
        Some(Ends::Longest) => format!("It was open for {} minutes, which is as long as it may be.", d.minutes),
        None => {
            if last >= w.used_at + NOTED {
                w.used_at = last;
                tx.put(&d)?;
            }
            return Ok(false);
        }
    };
    stop(tx, d, &why)?;
    Ok(true)
}

/// Keeps what a workbench has that is not pushed, in place of what it sent before.
pub(crate) fn keep(tx: &mut Tx, run: &Run, kept: &Kept) -> Result<Value, Fault> {
    let Some(b) = run.behind.as_ref().filter(|b| b.kind == DoorKind::Workbench) else {
        return Err(Fault::invalid("This step is no workbench."));
    };
    let mut d = doors::load(tx, &b.door)?;
    if let Some(old) = tx.get::<Unpushed>(&d.id)? {
        files::remove(tx, &old.file)?;
    }
    let file = crate::kept::file(tx, &hidden(), "unpushed.bundle", kept, d.opened_by.clone())?;
    tx.put(&Unpushed { door: d.id.clone(), file })?;
    if let Some(w) = d.workbench.as_mut() {
        w.saved_at = Some(tx.now());
    }
    tx.put(&d)?;
    Ok(Value::Null)
}

operation!(List: WorkbenchesIn => Page<Door>, "workbenches.list", "Workbenches", "Running environments that people opened on a branch, and closed ones whose work is still kept. The newest first. Of every place you can see, if you name none.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WorkbenchesIn {
    /// Such as `repo:k3f9`.
    #[serde(default)]
    pub place: Option<Scope>,
    /// Only your own.
    #[serde(default)]
    pub mine: bool,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: WorkbenchesIn) -> Result<Page<Door>, Fault> {
        if i.mine {
            let mut page = v.by::<Door>("own", &(&v.actor().member,), i.after.as_deref(), 50)?;
            page.items.retain(|d| i.place.as_ref().is_none_or(|p| d.place == *p));
            return Ok(page);
        }
        match &i.place {
            Some(p) => v.by::<Door>("workbenches", &(&p.0,), i.after.as_deref(), 50),
            None => v.by::<Door>("workbenches", &(), i.after.as_deref(), 50),
        }
    }
}

operation!(Forget: WhichWorkbench => Done, "workbenches.remove", "Remove workbench", "Removes a closed workbench and what was not pushed from it.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichWorkbench {
    pub workbench: String,
}
impl Command for Forget {
    fn run(tx: &mut Tx, i: WhichWorkbench) -> Result<Done, Fault> {
        let d = doors::load(tx, &i.workbench)?;
        if d.workbench.is_none() {
            return Err(Fault::not_found("such workbench"));
        }
        may_end(tx, &d)?;
        if d.state != DoorState::Closed {
            return Err(Fault::conflict("It is still open. Close it first with previews.close."));
        }
        tx.as_system("allowed above", |tx| gone(tx, &d)).map(|()| Done {})
    }
}
