//! Ways into what a machine runs: a running copy of a change for people to try (CI-14), and a
//! terminal in the environment of a step (CI-17).
//!
//! Behind each is a run of its own with only that step in it, which lasts until the door is closed.
//! Only when a person takes over the machine of an agent at work (FAC-7) is it that machine itself.
//! Machines only connect outwards, so they hold lines to a server open, and a server passes on what
//! visitors send. See `server::doors`.

use crate::definition::{Preview, Step};
use crate::engine::{self, Attempt, Doing, Start};
use crate::hands::{self, Desk};
use crate::model::*;
use crate::ops::{Done, in_places, operation};
use crate::runners::{self, SignedIn};
use crate::workbenches::{self, Workbench};
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Rings when a door has been open for as long as it may.
const CLOSING: &str = "workflows.doors";
const MINUTE: u64 = 60_000;
/// Hours, if a workflow does not say.
const HOURS: u64 = 8;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<List>()
        .query::<Get>()
        .command::<Close>()
        .command::<Again>()
        .command::<Terminal>()
        .command::<Enter>()
        .command::<Ready>()
        .query::<Line>()
        .timer(CLOSING, on_closing)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DoorKind {
    /// A web page or service that a step serves.
    Preview,
    /// A command line in the environment of a step.
    Terminal,
    /// A place to work on a branch, for whoever opened it. See [`crate::workbenches`].
    Workbench,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DoorState {
    /// A machine prepares it, or has yet to take it.
    Starting,
    Open,
    /// The machine of a workbench sends what is not pushed.
    Stopping,
    Closed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Door {
    pub id: String,
    pub place: Scope,
    pub kind: DoorKind,
    pub state: DoorState,
    pub name: String,
    /// In words, why it was closed.
    pub note: String,
    /// The run and step it was made from.
    pub from: String,
    pub at: u64,
    pub item: u64,
    pub step: String,
    pub workflow: String,
    pub version: u64,
    /// What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place.
    pub about: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contents: Option<Contents>,
    /// The run that keeps it open.
    pub run: String,
    /// Where the step serves, for a preview.
    pub port: u16,
    pub opened_by: kernel::Author,
    pub created_at: u64,
    pub created_seq: u64,
    /// When it was last started. Of the same, the one that was started last stays.
    pub started_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_at: Option<u64>,
    /// How long it stays open, in minutes.
    pub minutes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<u64>,
    /// For a terminal: the step's command runs before anyone can type.
    #[serde(default)]
    pub command_first: bool,
    /// What the item of the step stood for.
    #[serde(default)]
    pub each: Option<Value>,
    /// The agent at work whose machine this is. It waits until the person hands the machine back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_from: Option<String>,
    /// Which attempt of its step it is at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workbench: Option<Workbench>,
}
impl Record for Door {
    const TABLE: &'static str = "door";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        if let (DoorKind::Workbench, Some(c), Some(b)) = (self.kind, &self.contents, &self.branch) {
            let mut all = vec![
                index("own", (&self.opened_by.member, &c.repo, b)),
                index("workbenches", (&self.place.0, u64::MAX - self.created_seq)),
            ];
            if self.state != DoorState::Closed {
                all.push(index("branch", (&c.repo, b, self.created_seq)));
            }
            if let Some(run) = &self.opened_by.run {
                all.push(index("in", (run, &self.opened_by.member)));
            }
            return all;
        }
        let mut all = vec![
            index("place", (&self.place.0, u64::MAX - self.created_seq)),
            index("about", (&self.about, u64::MAX - self.created_seq)),
        ];
        if self.state != DoorState::Closed {
            all.push(index(
                "same",
                (&self.workflow, &self.step, &self.about, self.branch.as_deref().unwrap_or(""), self.created_seq),
            ));
            if let (Some(c), Some(b)) = (&self.contents, &self.branch) {
                all.push(index("branch", (&c.repo, b, self.created_seq)));
            }
        }
        all
    }
}
impl Door {
    /// The most minutes that its run may take. Longer than it is open, by the time to get ready,
    /// because the end of the run would come without a warning.
    pub(crate) fn lasts(&self) -> u64 {
        self.minutes + 60
    }
    pub fn subject(&self) -> String {
        match self.kind {
            DoorKind::Preview => format!("preview:{}", self.id),
            DoorKind::Terminal => format!("terminal:{}", self.id),
            DoorKind::Workbench => format!("workbench:{}", self.id),
        }
    }
}

/// What a run for a door does. Such a run has only one step in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunForDoor")]
pub struct Behind {
    pub door: String,
    pub kind: DoorKind,
    /// The step's position in the workflow.
    pub at: u64,
}

/// What a run for a door does, made of the step in its workflow.
pub(crate) fn step_for(d: &Door, s: &Step) -> Step {
    let mut s = s.clone();
    (s.needs, s.when, s.check, s.may_fail) = (Some(Vec::new()), None, None, false);
    // One item of a list is done as a step by itself.
    (s.each, s.split, s.preview, s.retries, s.cleanup) = (None, None, None, 0, false);
    (s.matrix, s.without) = Default::default();
    s.reuse.clear();
    if d.kind == DoorKind::Terminal {
        s.secrets.clear();
        s.prove.clear();
        s.keep.clear();
    }
    if d.kind == DoorKind::Workbench {
        workbenches::as_command(&mut s);
    }
    s.minutes = Some(d.lasts());
    s
}
pub(crate) fn load(v: &View, id: &str) -> Result<Door, Fault> {
    v.get::<Door>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such preview or terminal"))
}

pub(crate) fn tell(tx: &mut Tx, d: &Door) -> Result<(), Fault> {
    let e = DoorMoved { door: d.id.clone(), kind: d.kind, about: d.about.clone(), state: d.state };
    tx.emit(&d.place, &d.subject(), &e)
}
/// Starts the run that is to keep it open.
fn begin(tx: &mut Tx, d: &mut Door) -> Result<Result<(), String>, Fault> {
    let gone = || Ok(Err("Its workflow or its run is gone.".to_owned()));
    let Some(w) = tx.get::<Workflow>(&d.workflow)? else { return gone() };
    let Some(from) = tx.get::<Run>(&d.from)? else { return gone() };
    let cause = Cause {
        by: StartedBy::Workflow,
        event: from.cause.event.clone(),
        author: None,
        run: Some(from.id.clone()),
        repeats: None,
        replays: None,
    };
    let s = Start {
        contents: from.contents.clone(),
        inputs: from.inputs.clone(),
        asked_by: Some(d.opened_by.member.clone()),
        untrusted: from.untrusted || tx.is_untrusted_run(&from.id)?,
        edited: from.edited,
        behind: Some(Behind { door: d.id.clone(), kind: d.kind, at: d.at }),
        under: from.under.clone(),
        parent: Some(from),
        ..Start::new(cause)
    };
    // The run finds the door when it starts.
    (d.state, d.started_seq) = (DoorState::Starting, tx.seq());
    (d.opened_at, d.until, d.closed_at) = (None, None, None);
    d.note = String::new();
    tx.put(d)?;
    match engine::start(tx, &w, d.version, s)? {
        Ok(r) => {
            d.run = r.id;
            tx.put(d)?;
            tell(tx, d)?;
            Ok(Ok(()))
        }
        Err((_, why)) => {
            tx.remove(d)?;
            Ok(Err(why))
        }
    }
}
fn new(tx: &mut Tx, from: &Run, s: &StepRun, kind: DoorKind, name: String) -> Door {
    Door {
        id: tx.new_id(),
        place: from.place.clone(),
        kind,
        state: DoorState::Starting,
        name,
        note: String::new(),
        from: from.id.clone(),
        at: s.at,
        item: s.item,
        step: s.id.clone(),
        workflow: from.workflow.clone(),
        version: from.version,
        about: from.about.clone(),
        branch: from.cause.event["data"]["branch"].as_str().map(Into::into),
        contents: from.contents.clone(),
        run: String::new(),
        port: 0,
        opened_by: Author { member: from.asked_by.clone().unwrap_or_default(), client: None, run: None },
        created_at: tx.now(),
        created_seq: tx.seq(),
        started_seq: tx.seq(),
        opened_at: None,
        minutes: HOURS * 60,
        until: None,
        closed_at: None,
        command_first: false,
        each: s.each.clone(),
        taken_from: None,
        attempt: None,
        workbench: None,
    }
}

/// A step asks for a preview. Gives its identifier, or in words why there is none.
pub(crate) fn ask(tx: &mut Tx, doing: &Doing, i: usize, p: &Preview) -> Result<Result<String, String>, Fault> {
    let name = doing.step(i)?.title().to_owned();
    let mut d = new(tx, &doing.run, &doing.steps[i], DoorKind::Preview, name);
    if d.opened_by.member.is_empty() {
        d.opened_by.member.clone_from(&doing.workflow.owner);
    }
    (d.port, d.minutes) = (p.port, p.hours.unwrap_or(HOURS) * 60);
    Ok(begin(tx, &mut d)?.map(|()| d.id))
}

/// Closes it for a reason that people are shown. What keeps it open is stopped.
pub(crate) fn close(tx: &mut Tx, mut d: Door, why: &str) -> Result<Door, Fault> {
    if d.state == DoorState::Closed {
        return Ok(d);
    }
    let was = d.state;
    (d.state, d.closed_at) = (DoorState::Closed, Some(tx.now()));
    d.note = crate::expr::cut(why, 500);
    if d.kind == DoorKind::Workbench {
        workbenches::closing(tx, &mut d)?;
    }
    tx.put(&d)?;
    tell(tx, &d)?;
    for h in tx.list::<Holder>(&(&d.id,), None, usize::MAX)?.items {
        tx.remove(&h)?;
    }
    if d.taken_from.is_some() {
        return handed_back(tx, &d).map(|()| d);
    }
    if was == DoorState::Starting && d.kind == DoorKind::Preview {
        engine::shown(tx, &d, false, why)?;
    }
    engine::stop(tx, &d.run, why)?;
    Ok(d)
}
/// Lets a person into the machine that an agent works on now, where the agent's own access is not
/// theirs. The agent waits meanwhile. Whoever calls this has decided that the person may, and calls it
/// as the system. If somebody is there already, that is where they go.
pub fn take_over(tx: &mut Tx, a: &Attempt, who: Author, minutes: u64) -> Result<Door, Fault> {
    let doing = Doing::named(tx, a)?;
    let step = doing.live(a).map(|i| &doing.steps[i]).filter(|s| s.hold.is_some());
    if step.is_some() && doing.acts(a).is_none() {
        return Err(Fault::conflict("The run is paused, and its machine holds still. Let the run go on first."));
    }
    let desk = step.map(|s| hands::desk(tx, s)).transpose()?.flatten().filter(|d| d.closing.is_none());
    let (Some(step), Some(mut desk)) = (step, desk) else {
        return Err(Fault::conflict("This agent has no machine now. It gets one when it first needs it."));
    };
    if let Some(d) = &desk.taken {
        return load(tx, d);
    }
    let mut d = new(tx, &doing.run, step, DoorKind::Terminal, step.name.clone());
    (d.opened_by, d.minutes, d.run) = (who, minutes, doing.run.id.clone());
    (d.taken_from, d.attempt) = (Some(desk.lent.member.clone()), Some(a.attempt));
    desk.taken = Some(d.id.clone());
    tx.put(&desk)?;
    tx.put(&d)?;
    tell(tx, &d)?;
    Ok(d)
}
/// The agent has its machine for itself again.
fn handed_back(tx: &mut Tx, d: &Door) -> Result<(), Fault> {
    let key = (d.run.clone(), d.at, d.item);
    let Some(mut desk) = tx.get::<Desk>(&key)?.filter(|k| k.taken.as_ref() == Some(&d.id)) else { return Ok(()) };
    desk.taken = None;
    tx.put(&desk)?;
    let (run, at, item) = key;
    let e = HandedBack { run, at, item, attempt: d.attempt.unwrap_or_default(), door: d.id.clone() };
    tx.emit(&d.place, &run_subject(&d.run), &e)
}
/// Where a person is at the machine of this attempt, if anywhere.
pub fn at_machine(v: &View, a: &Attempt) -> Result<Option<Door>, Fault> {
    let desk = v.get::<Desk>(&(a.run.clone(), a.at, a.item))?;
    let door = desk.and_then(|d| d.taken).map(|d| load(v, &d)).transpose()?;
    Ok(door.filter(|d| d.attempt == Some(a.attempt)))
}
/// Hands a machine back to its agent, for a reason that people are shown.
pub fn hand_back(tx: &mut Tx, door: &str, why: &str) -> Result<(), Fault> {
    let d = load(tx, door)?;
    close(tx, d, why).map(drop)
}
/// A step loses the machine it had. Nobody can be in there any longer.
pub(crate) fn machine_left(tx: &mut Tx, s: &StepRun) -> Result<(), Fault> {
    hand_back_from(tx, s, "The agent's machine is gone, because its step ended or was stopped.")
}
/// Whoever is at the machine of this step gives it back now, for a reason that people are shown.
pub(crate) fn hand_back_from(tx: &mut Tx, s: &StepRun, why: &str) -> Result<(), Fault> {
    match hands::desk(tx, s)?.and_then(|d| d.taken) {
        Some(d) => hand_back(tx, &d, why),
        None => Ok(()),
    }
}

/// The run behind a door ended. If nobody closed the door, that is why it is closed now.
pub(crate) fn run_ended(tx: &mut Tx, run: &Run, b: &Behind) -> Result<(), Fault> {
    let Some(d) = tx.get::<Door>(&b.door)? else { return Ok(()) };
    if d.run != run.id || d.state == DoorState::Closed {
        return Ok(());
    }
    let step = tx.list::<StepRun>(&(&run.id,), None, 1)?.items.pop().map(|s| s.note).filter(|n| !n.is_empty());
    let why = match (step, run.state) {
        (Some(n), _) => n,
        (None, RunState::Succeeded) if d.kind != DoorKind::Preview => "Its shell was left.".into(),
        (None, RunState::Succeeded) => "Its command ended by itself.".into(),
        (None, _) => run.note.clone(),
    };
    close(tx, d, &why).map(|_| ())
}
fn on_closing(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let Some(d) = tx.get::<Door>(&payload["door"].as_str().unwrap_or_default().to_owned())? else { return Ok(()) };
    if d.until.is_some_and(|u| u <= tx.now()) {
        close(tx, d, "It was open for as long as it may be.")?;
    }
    Ok(())
}
/// What previews were about is over, such as a pull request that was merged or closed (CI-14).
pub fn over(tx: &mut Tx, about: &str, why: &str) -> Result<(), Fault> {
    for d in tx.by::<Door>("about", &(about,), None, usize::MAX)?.items {
        close(tx, d, why)?;
    }
    Ok(())
}
/// The branch that previews were of was deleted.
pub fn branch_gone(tx: &mut Tx, repo: &str, branch: &str) -> Result<(), Fault> {
    for d in tx.by::<Door>("branch", &(repo, branch), None, usize::MAX)?.items {
        let why = "Its branch was deleted.";
        if d.kind == DoorKind::Workbench {
            workbenches::stop(tx, d, why)?
        } else {
            close(tx, d, why)?
        };
    }
    Ok(())
}

operation!(List: DoorsIn => Page<Door>, "previews.list", "Previews", "Running copies of changes that people can try, and terminals in the environment of a step. The newest first. Of every place you can see, if you name none.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DoorsIn {
    #[serde(default)]
    pub place: Option<Scope>,
    /// Only those made for this, such as `pull:k3f9`.
    #[serde(default)]
    pub about: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: DoorsIn) -> Result<Page<Door>, Fault> {
        match &i.about {
            Some(a) => v.by::<Door>("about", &(a,), i.after.as_deref(), 50),
            None => in_places(v, i.place.as_ref(), i.after.as_deref()),
        }
    }
}
operation!(Get: WhichDoor => Door, "previews.get", "Preview", "One preview or terminal: whether it is open, what it was made from, and until when it lasts.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichDoor {
    pub preview: String,
}
impl Query for Get {
    fn run(v: &View, i: WhichDoor) -> Result<Door, Fault> {
        load(v, &i.preview)
    }
}

/// Who may do something with it. A terminal can do whatever its step can, so it takes more.
fn may(v: &View, d: &Door, level: Level) -> Result<(), Fault> {
    match d.kind {
        DoorKind::Preview => return v.require(&d.place, level).map(|_| ()),
        DoorKind::Workbench if level == Level::Read => return workbenches::may_enter(v, d),
        DoorKind::Workbench => return workbenches::may_end(v, d),
        DoorKind::Terminal => {}
    }
    let me = v.actor();
    if d.taken_from.is_some() {
        // Whoever took it over was let in there, and on it is what the agent read.
        let least = if me.member == d.opened_by.member { Level::Read } else { Level::Manage };
        v.require(&d.place, least)?;
        crate::ops::may_know(v, &d.run)?;
    } else {
        v.require(&d.place, Level::Manage)?;
    }
    let person = v.get::<Member>(&me.member)?.is_some_and(|m| m.kind == MemberKind::Person);
    if !person || me.run.is_some() {
        return Err(Fault::refuse(RefusalCode::NeedsPerson, "Only a person can use a terminal."));
    }
    Ok(())
}

operation!(Close: WhichDoor => Door, "previews.close", "Close preview", "Ends a preview, terminal or workbench now, and gives its machine back. What was not pushed from a workbench is kept.");
impl Command for Close {
    fn run(tx: &mut Tx, i: WhichDoor) -> Result<Door, Fault> {
        let d = load(tx, &i.preview)?;
        may(tx, &d, Level::Write)?;
        let who = tx.get::<Member>(&tx.actor().member)?.map_or_else(|| "someone".into(), |m| m.name);
        let done = if d.taken_from.is_some() { "Handed back" } else { "Closed" };
        let why = format!("{done} by {who}.");
        let by_its_agent = tx.actor().run.is_some() && tx.actor().member == d.opened_by.member;
        tx.as_system("allowed above", |tx| {
            if d.kind == DoorKind::Workbench && by_its_agent {
                return crate::lodging::leave(tx, d, &why);
            }
            if d.kind == DoorKind::Workbench { workbenches::stop(tx, d, &why) } else { close(tx, d, &why) }
        })
    }
}
operation!(Again: WhichDoor => Door, "previews.start_again", "Start preview again", "Starts a closed preview again, from the same version of the code.");
impl Command for Again {
    fn run(tx: &mut Tx, i: WhichDoor) -> Result<Door, Fault> {
        let mut d = load(tx, &i.preview)?;
        if d.kind == DoorKind::Workbench {
            workbenches::may_enter(tx, &d)?;
            return workbenches::again(tx, &d);
        }
        may(tx, &d, Level::Write)?;
        if d.state != DoorState::Closed {
            return Err(Fault::conflict("It is not closed."));
        }
        if d.taken_from.is_some() {
            return Err(Fault::conflict("This was the machine of an agent at work. Take it over again from its run."));
        }
        d.opened_by = tx.actor().author();
        tx.as_system("allowed above", |tx| match begin(tx, &mut d)? {
            Ok(()) => Ok(d),
            Err(why) => Err(Fault::conflict(why)),
        })
    }
}

operation!(Terminal: TerminalIn => Door, "runs.open_terminal", "Open terminal", "Opens a terminal in the environment of a step that has ended: the same image, code, files and services, but none of its secrets. Who opens it, and when, is recorded.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TerminalIn {
    pub run: String,
    /// The step's position, from `runs.get`.
    pub at: u64,
    #[serde(default)]
    pub item: u64,
    /// How long it stays open. 30 if left out, and 240 at most.
    #[serde(default)]
    pub minutes: Option<u64>,
    /// Runs the step's command first, so that what it left behind can be looked at.
    #[serde(default)]
    pub command_first: bool,
}
impl Command for Terminal {
    fn run(tx: &mut Tx, i: TerminalIn) -> Result<Door, Fault> {
        let run = tx.get::<Run>(&i.run)?.ok_or_else(|| Fault::not_found("such run"))?;
        let s = tx.get::<StepRun>(&(i.run.clone(), i.at, i.item))?.ok_or_else(|| Fault::not_found("such step"))?;
        let minutes = i.minutes.unwrap_or(30);
        if !(1..=240).contains(&minutes) {
            return Err(Fault::invalid("A terminal can be open from 1 to 240 minutes."));
        }
        let mut d = new(tx, &run, &s, DoorKind::Terminal, s.name.clone());
        may(tx, &d, Level::Manage)?;
        d.opened_by = tx.actor().author();
        (d.minutes, d.command_first) = (minutes, i.command_first);
        if !run.state.is_final() {
            return Err(Fault::conflict("This run has not ended. A terminal opens in a run that has."));
        }
        if run.deploys.is_some() || run.behind.is_some() {
            return Err(Fault::conflict("Open it in the run that asked for this one."));
        }
        if s.kind != crate::definition::Kind::Command || s.items.is_some() || s.attempt == 0 {
            return Err(Fault::conflict("Only a command that ran has an environment to look into."));
        }
        tx.as_system("allowed above", |tx| match begin(tx, &mut d)? {
            Ok(()) => Ok(d),
            Err(why) => Err(Fault::conflict(why)),
        })
    }
}

operation!(Enter: WhichDoor => Door, "previews.enter", "Enter preview", "Lets you into an open preview or terminal, and records that you were there. Its page does this for you.");
impl Command for Enter {
    fn run(tx: &mut Tx, i: WhichDoor) -> Result<Door, Fault> {
        let d = load(tx, &i.preview)?;
        may(tx, &d, Level::Read)?;
        if d.state != DoorState::Open {
            let why = match d.state {
                DoorState::Starting => "It is not ready yet.",
                _ => "It is closed.",
            };
            return Err(Fault::conflict(why));
        }
        tx.as_system("allowed above", |tx| tx.emit(&d.place, &d.subject(), &DoorEntered { door: d.id.clone() }))?;
        Ok(d)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineDoorIn")]
pub struct HeldIn {
    #[serde(flatten)]
    pub machine: SignedIn,
    pub attempt: Attempt,
}
/// The door behind which this machine does a step. Runs as the system.
fn behind(v: &View, i: &HeldIn) -> Result<Door, Fault> {
    let m = runners::who(v, &i.machine)?;
    let s = v.get::<StepRun>(&(i.attempt.run.clone(), i.attempt.at, i.attempt.item))?;
    let holds = |h: &Hold| h.runner == m.id && h.until > v.now();
    let mine = s.is_some_and(|s| s.attempt == i.attempt.attempt && s.hold.as_ref().is_some_and(holds));
    let run = v.get::<Run>(&i.attempt.run)?.filter(|_| mine);
    let taken = v.get::<Desk>(&(i.attempt.run.clone(), i.attempt.at, i.attempt.item))?.and_then(|d| d.taken);
    match run.and_then(|r| r.behind.map(|b| b.door).or(taken)) {
        Some(d) => load(v, &d),
        None => Err(Fault::conflict("This step is no longer yours.")),
    }
}
operation!(Ready: HeldIn => Done, "machines.ready", "Preview is ready", "For the runner program: what it does can now be visited.");
impl Command for Ready {
    fn run(tx: &mut Tx, i: HeldIn) -> Result<Done, Fault> {
        tx.as_system(runners::WHY, |tx| {
            let mut d = behind(tx, &i)?;
            if d.state != DoorState::Starting {
                return Ok(Done {});
            }
            let until = tx.now() + d.minutes * MINUTE;
            (d.state, d.opened_at, d.until) = (DoorState::Open, Some(tx.now()), Some(until));
            if let Some(w) = d.workbench.as_mut() {
                w.used_at = tx.now();
            }
            tx.put(&d)?;
            tell(tx, &d)?;
            if d.kind == DoorKind::Workbench {
                // Its machine asks every few seconds whether it has to stop.
                return Ok(Done {});
            }
            tx.at(CLOSING, &d.place, json!({ "door": d.id }), until)?;
            if d.kind == DoorKind::Preview {
                for old in tx
                    .by::<Door>(
                        "same",
                        &(&d.workflow, &d.step, &d.about, d.branch.as_deref().unwrap_or("")),
                        None,
                        usize::MAX,
                    )?
                    .items
                {
                    if old.kind == d.kind && old.started_seq < d.started_seq {
                        close(tx, old, "A newer version took its place.")?;
                    }
                }
                engine::shown(tx, &d, true, "")?;
            }
            Ok(Done {})
        })
    }
}
operation!(Line: HeldIn => Door, "machines.line", "Whose line is this", "For the server: whether this machine may hold lines open for visitors, and for which preview or terminal.");
impl Query for Line {
    fn run(v: &View, i: HeldIn) -> Result<Door, Fault> {
        let d = v.as_system(runners::WHY, |v| behind(v, &i))?;
        // The machine hears in a moment that it can stop.
        if d.state == DoorState::Closed { Err(Fault::conflict("It is closed.")) } else { Ok(d) }
    }
}

/// Whether whoever asks may still be where they went in.
pub fn may_stay(v: &View, door: &str) -> Result<bool, Fault> {
    let d = load(v, door)?;
    may(v, &d, Level::Read)?;
    Ok(d.state == DoorState::Open)
}

/// A server to which a machine holds lines for this door, so that the others can ask it for one.
#[derive(Clone, Serialize, Deserialize)]
struct Holder {
    door: String,
    server: String,
}
impl Record for Holder {
    const TABLE: &'static str = "door_holder";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.door.clone(), self.server.clone())
    }
    fn scope(&self) -> Scope {
        // Nobody can read where servers are.
        Scope("servers".into())
    }
}
/// Remembers that `server` has lines for this door.
pub fn held_at(tx: &mut Tx, door: &str, server: &str) -> Result<(), Fault> {
    tx.put(&Holder { door: door.into(), server: server.into() })
}
pub fn holders(v: &View, door: &str) -> Result<Vec<String>, Fault> {
    let all = v.list::<Holder>(&(door,), None, 100)?.items;
    Ok(all.into_iter().map(|h| h.server).collect())
}
