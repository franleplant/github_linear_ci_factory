//! The machines that carry out commands and agents (CI-15). They connect outwards, ask for work,
//! and bring back results. A machine signs in with a key of its own that is good for nothing else.

use crate::definition::{CacheOf, Keep, Kind, Service, Size};
use crate::engine::{Attempt, Doing, finish_step};
use crate::expr;
use crate::kinds::Is;
use crate::model::*;
use crate::ops::{Done, operation};
use crate::results::Repeated;
use kernel::log::sha256_hex;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Add>()
        .query::<List>()
        .command::<Remove>()
        .query::<Waiting>()
        .command::<Report>()
        .command::<Take>()
        .command::<Renew>()
        .command::<Finish>()
        .query::<Values>()
        .event::<MachineAdded>()
        .event::<MachineRemoved>()
}

const NOT_HASH: &str = "Give the hash as a SHA-256 in lower-case hexadecimal.";
fn is_hash(h: &str) -> bool {
    h.len() == 64 && h.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

/// How long a machine may say nothing before its step is given to another.
pub const HOLD: u64 = 60_000;

#[derive(Serialize, JsonSchema)]
pub struct MachineAdded {
    pub machine: String,
}
impl EventType for MachineAdded {
    const KIND: &'static str = "machine.added";
    const ABOUT: &'static str = "A machine was attached to run work.";
}
#[derive(Serialize, JsonSchema)]
pub struct MachineRemoved {
    pub machine: String,
}
impl EventType for MachineRemoved {
    const KIND: &'static str = "machine.removed";
    const ABOUT: &'static str = "A machine was detached and gets no more work.";
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Machine {
    pub id: String,
    /// It does work only for this team or repository, or for all if this is `org`.
    pub place: Scope,
    pub name: String,
    /// The group that steps can ask for with `machines`.
    pub group: String,
    /// What it said about itself. Absent until its runner program was started once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<Is>,
    pub added_by: Author,
    pub added_at: u64,
    /// When it last took, reported or asked for work.
    pub seen_at: u64,
    /// It can hold still all that runs in a step, with its files and memory, for as long as a run is paused.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stills: bool,
}
impl Record for Machine {
    const TABLE: &'static str = "machine";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("place", (&self.place.0, &self.name))]
    }
}
/// Kept apart from what people can read.
#[derive(Clone, Serialize, Deserialize)]
struct MachineKey {
    machine: String,
    hash: String,
}
impl Record for MachineKey {
    const TABLE: &'static str = "machine_key";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.machine.clone()
    }
    fn scope(&self) -> Scope {
        // Nobody can read this place, so only Plumbline itself sees the key.
        Scope("machine_keys".into())
    }
}

operation!(Add: AddIn => Machine, "machines.add", "Attach machine", "Attaches one of your own machines to run commands and agents. Then start the runner program on it with the same key.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineAddIn")]
pub struct AddIn {
    /// `org` to work for everyone, or a team or repository to work only for that.
    pub place: Scope,
    pub name: String,
    /// The group that steps ask for with `machines`, such as `gpu`. Empty if left out. Steps can always
    /// ask for what the machine is, such as `linux-arm64`, without a group.
    #[serde(default)]
    pub group: String,
    /// SHA-256, in lower-case hexadecimal, of a random key of at least 32 bytes. Plumbline never sees the
    /// key itself.
    pub hash: String,
}
impl Command for Add {
    fn run(tx: &mut Tx, i: AddIn) -> Result<Machine, Fault> {
        tx.require(&i.place, Level::Manage)?;
        let name = i.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > 100 || i.group.chars().count() > 100 {
            return Err(Fault::invalid("A name has 1 to 100 characters, and a group at most 100."));
        }
        if !is_hash(&i.hash) {
            return Err(Fault::invalid(NOT_HASH));
        }
        let m = Machine {
            id: tx.new_id(),
            place: i.place,
            name,
            group: i.group,
            is: None,
            added_by: tx.actor().author(),
            added_at: tx.now(),
            seen_at: 0,
            stills: false,
        };
        tx.put(&m)?;
        let key = MachineKey { machine: m.id.clone(), hash: i.hash };
        tx.as_system("a key is stored where nobody can read it", |tx| tx.put(&key))?;
        tx.emit(&m.place, &format!("machine:{}", m.id), &MachineAdded { machine: m.id.clone() })?;
        Ok(m)
    }
}

operation!(List: ListIn => Page<Listed>, "machines.list", "Machines", "The machines attached to a place, whether each is answering, and what it is doing. Of every place you can see, if you name none.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineListIn")]
pub struct ListIn {
    #[serde(default)]
    pub place: Option<Scope>,
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineList")]
pub struct Listed {
    pub machine: Machine,
    /// It was heard from in the last two minutes.
    pub answering: bool,
    pub doing: Vec<StepRun>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Listed>, Fault> {
        let page = crate::ops::in_places::<Machine>(v, i.place.as_ref(), i.after.as_deref())?;
        let mut items = Vec::new();
        for m in page.items {
            items.push(Listed {
                answering: m.seen_at > 0 && v.now().saturating_sub(m.seen_at) < 120_000,
                doing: v.by("held", &(&m.id,), None, 100)?.items,
                machine: m,
            });
        }
        Ok(Page { items, next: page.next })
    }
}

operation!(Remove: Which => Done, "machines.remove", "Detach machine", "Detaches a machine. What it was doing is given to another.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WhichMachine")]
pub struct Which {
    pub machine: String,
}
impl Command for Remove {
    fn run(tx: &mut Tx, i: Which) -> Result<Done, Fault> {
        let m = tx.get::<Machine>(&i.machine)?.ok_or_else(|| Fault::not_found("such machine"))?;
        tx.remove(&m)?;
        tx.as_system("the key goes with its machine", |tx| match tx.get::<MachineKey>(&m.id)? {
            Some(k) => tx.remove(&k),
            None => Ok(()),
        })?;
        tx.emit(&m.place, &format!("machine:{}", m.id), &MachineRemoved { machine: m.id.clone() })?;
        tx.as_system("steps that only it could do need not wait", |tx| crate::kinds::changed(tx, &m))?;
        Ok(Done {})
    }
}

operation!(Report: ReportIn => Machine, "machines.report", "Say what a machine is", "For the runner program: that the machine is there, and what it is. Call it at the start, and every minute while there is no work.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineReportIn")]
pub struct ReportIn {
    #[serde(flatten)]
    pub machine: SignedIn,
    /// Steps can then ask for it by its kind, such as `linux-arm64`, and it gets none that are too large
    /// for it. Left out, it keeps what it said before.
    #[serde(default)]
    pub is: Option<Is>,
}
impl Command for Report {
    fn run(tx: &mut Tx, i: ReportIn) -> Result<Machine, Fault> {
        if i.is.as_ref().is_some_and(|is| !is.is_sound()) {
            return Err(Fault::invalid(
                "Name the system and the processor in small letters, such as linux and arm64, and say how many processors and MB of memory it has.",
            ));
        }
        tx.as_system(WHY, |tx| {
            let was = who(tx, &i.machine)?;
            let m = Machine { seen_at: tx.now(), is: i.is.or(was.is.clone()), ..was.clone() };
            tx.put(&m)?;
            if was.is.is_some() && m.is != was.is {
                crate::kinds::changed(tx, &was)?;
            }
            Ok(m)
        })
    }
}

#[derive(Clone, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineSignedIn")]
pub struct SignedIn {
    pub machine: String,
    /// The key its hash was given for.
    pub key: String,
}
/// Says the same whether the machine does not exist or the key is wrong. Runs as the system.
pub(crate) fn who(v: &View, s: &SignedIn) -> Result<Machine, Fault> {
    let good = v.get::<MachineKey>(&s.machine)?.is_some_and(|k| k.hash == sha256_hex(s.key.as_bytes()));
    match v.get::<Machine>(&s.machine)? {
        Some(m) if good => Ok(m),
        _ => Err(Fault::refuse(op::RefusalCode::SignIn, "This machine is not attached, or its key is wrong.")),
    }
}
pub(crate) const WHY: &str = "a machine is let in by its key, and has no access of its own";

operation!(Waiting: SignedIn => WaitingOut, "machines.waiting", "Is there work", "For the runner program: whether there is work this machine could take.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineWaiting")]
pub struct WaitingOut {
    pub work: bool,
}
impl Query for Waiting {
    fn run(v: &View, i: SignedIn) -> Result<WaitingOut, Fault> {
        v.as_system(WHY, |v| Ok(WaitingOut { work: crate::kinds::next(v, &who(v, &i)?)?.is_some() }))
    }
}

/// Everything a machine needs to carry out a step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineWork")]
pub struct Work {
    pub attempt: Attempt,
    pub workflow: String,
    pub name: String,
    pub kind: Kind,
    /// For a command. What an agent wants done is asked for with `machines.errand`.
    pub command: Option<String>,
    /// Commands that prepare the container first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<String>,
    pub env: BTreeMap<String, String>,
    pub image: Option<String>,
    pub size: Size,
    pub services: Vec<Service>,
    pub keep: Vec<Keep>,
    /// Files that earlier steps kept and this one takes: where each goes, and what to fetch.
    pub take: BTreeMap<String, String>,
    pub cache: Vec<CacheOf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<Part>,
    /// People are let in while it runs: to its port, or to a terminal beside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<LetIn>,
    /// Failures of earlier attempts and runs that have to be tried again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cases: Vec<FailedCase>,
    /// The names of secrets to ask for with `machines.secrets`, and to set in the environment.
    pub secrets: Vec<String>,
    /// Proofs of who it is, which `machines.secrets` gives too: the environment variable that says where
    /// each is, and the service it is for.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prove: BTreeMap<String, String>,
    /// The only network addresses it may reach.
    pub reach: Vec<String>,
    /// The contents to work on.
    pub contents: Option<Contents>,
    /// The only files of those contents that the command is given, because its result is used again
    /// while they stay the same. All of them, if empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only: Vec<String>,
    /// When it has to have ended, in milliseconds since 1970.
    pub until: u64,
    /// Say something before this, or the step is given to another machine.
    pub hold_until: u64,
}

/// How people are let in to what a machine does. See [`crate::doors`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineDoor")]
pub struct LetIn {
    pub id: String,
    pub kind: crate::doors::DoorKind,
    pub port: u16,
    /// For a terminal: run the command before anyone can type.
    pub command_first: bool,
    /// For a workbench: the branch it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// For a workbench that was there before: the file with what was not pushed from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unpushed: Option<String>,
    /// For a workbench: an agent works in it, and what it wants done is asked for with
    /// `machines.errand`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub agent: bool,
}

/// Which part of the test files is this step's. All parts divide them with [`crate::results::divide`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineSplit")]
pub struct Part {
    pub files: String,
    /// Counted from 1.
    pub part: u64,
    pub into: u64,
    /// How long each file took before, in milliseconds.
    pub took: BTreeMap<String, u64>,
}

operation!(Take: TakeIn => TakeOut, "machines.take", "Take work", "For the runner program: takes the next step, held for a minute at a time.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineTakeIn")]
pub struct TakeIn {
    #[serde(flatten)]
    pub machine: SignedIn,
    /// What it is already doing. A step it holds and does not list here is given to it again,
    /// because the answer that gave it was lost.
    #[serde(default)]
    pub doing: Vec<Attempt>,
    /// SHA-256, in lower-case hexadecimal, of a new random token. With it the step can fetch code
    /// and use Plumbline as its run, until it ends.
    #[serde(default)]
    pub token_hash: Option<String>,
    /// It does what `still` in the answer to `machines.errand` asks for.
    #[serde(default)]
    pub stills: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineTaken")]
pub struct TakeOut {
    pub work: Option<Work>,
}
impl Command for Take {
    fn run(tx: &mut Tx, i: TakeIn) -> Result<TakeOut, Fault> {
        tx.as_system(WHY, |tx| {
            let mut m = who(tx, &i.machine)?;
            if i.token_hash.as_ref().is_some_and(|h| !is_hash(h)) {
                return Err(Fault::invalid(NOT_HASH));
            }
            // Someone else's token would be taken over by this one.
            if let Some(h) = &i.token_hash
                && tx.get::<kernel::access::Token>(h)?.is_some()
            {
                return Err(Fault::conflict("This token is already in use. Make a new one."));
            }
            (m.seen_at, m.stills) = (tx.now(), i.stills);
            tx.put(&m)?;
            for s in tx.by::<StepRun>("held", &(&m.id,), None, usize::MAX)?.items {
                let a = Attempt { run: s.run.clone(), at: s.at, item: s.item, attempt: s.attempt };
                if !i.doing.contains(&a) && s.hold.as_ref().is_some_and(|h| h.until > tx.now()) {
                    let mut doing = Doing::load(tx, &s.run)?;
                    // The runner may have been started again. Then what the agent had made there is gone,
                    // and nobody knows how far the last thing it wanted got, so it is not done again.
                    if let Some(at) = doing.live(&a)
                        && crate::hands::desk(tx, &s)?.is_some()
                    {
                        crate::hands::gone(
                            tx,
                            &mut doing,
                            at,
                            &a,
                            "The machine was started again during this, so nobody knows how far it got.",
                        )?;
                        doing.save(tx)?;
                        continue;
                    }
                    crate::lodging::again(tx, &doing.run)?;
                    if let Some(at) = doing.live(&a)
                        && let Ok(work) = work(tx, &doing, at)?
                    {
                        if let Some(h) = i.token_hash {
                            doing.let_in(tx, at, h)?;
                            doing.save(tx)?;
                        }
                        return Ok(TakeOut { work: Some(work) });
                    }
                }
            }
            // A step whose values cannot be worked out fails here, and the next one is tried.
            while let Some(s) = crate::kinds::next(tx, &m)? {
                let mut doing = Doing::load(tx, &s.run)?;
                let at = doing.find(s.at, s.item).ok_or_else(|| Fault::Broken("an offered step is missing".into()))?;
                let until = tx.now() + HOLD;
                doing.take(tx, at, &m.id, until)?;
                let given = match crate::secrets::give(tx, &doing, at)? {
                    Ok(()) => crate::proofs::give(tx, &doing, at)?,
                    Err(why) => Err(why),
                };
                let found = match given {
                    Ok(()) => work(tx, &doing, at)?,
                    Err(why) => Err(why),
                };
                match (&found, &i.token_hash) {
                    (Err(why), _) if s.kind == Kind::Agent => {
                        let a = Attempt { run: s.run.clone(), at: s.at, item: s.item, attempt: s.attempt };
                        crate::hands::gone(tx, &mut doing, at, &a, why)?;
                    }
                    (Err(why), _) => doing.end(tx, at, false, Value::Null, why)?,
                    (Ok(_), Some(h)) => doing.let_in(tx, at, h.clone())?,
                    (Ok(_), None) => {}
                }
                doing.go(tx)?;
                doing.save(tx)?;
                if let Ok(work) = found {
                    return Ok(TakeOut { work: Some(work) });
                }
            }
            Ok(TakeOut { work: None })
        })
    }
}
pub(crate) fn work(v: &View, doing: &Doing, i: usize) -> Result<Result<Work, String>, Fault> {
    let (s, d) = (&doing.steps[i], doing.step(i)?);
    let about = doing.about(Some(i));
    let filled = expr::fill(&json!({ "env": d.env, "services": d.services, "image": d.image }), &about);
    let mut filled = match filled {
        Ok(v) => v,
        Err(why) => return Ok(Err(why)),
    };
    let own = crate::hands::desk(v, s)?;
    let mut env = BTreeMap::new();
    if let Value::Object(all) = filled["env"].take() {
        for (k, v) in all {
            let text = match v {
                Value::String(s) => s,
                Value::Null => String::new(),
                v => v.to_string(),
            };
            env.insert(k, text);
        }
    }
    if let Some(d) = &own {
        for who in ["AUTHOR", "COMMITTER"] {
            env.entry(format!("GIT_{who}_NAME")).or_insert_with(|| d.lent.name.clone());
            env.entry(format!("GIT_{who}_EMAIL")).or_insert_with(|| format!("{}@agents.invalid", d.lent.member));
        }
    }
    let mut take = BTreeMap::new();
    for a in crate::reuse::for_steps(v, &doing.run)? {
        if d.take.contains(&a.step) {
            let name = if a.item == 0 { a.name } else { format!("{}-{}/{}", a.step, a.item, a.name) };
            take.insert(name, a.file);
        }
    }
    let door = match &doing.run.behind {
        Some(b) => {
            let d = crate::doors::load(v, &b.door)?;
            let is_workbench = d.kind == crate::doors::DoorKind::Workbench;
            let unpushed = if is_workbench { crate::workbenches::unpushed(v, &d.id)? } else { None };
            if is_workbench && let Some(m) = v.get::<Member>(&d.opened_by.member)? {
                for who in ["AUTHOR", "COMMITTER"] {
                    env.entry(format!("GIT_{who}_NAME")).or_insert_with(|| m.name.clone());
                    env.entry(format!("GIT_{who}_EMAIL")).or_insert_with(|| format!("{}@members.invalid", m.id));
                }
            }
            Some(LetIn {
                branch: d.branch.filter(|_| is_workbench),
                unpushed,
                agent: is_workbench && d.opened_by.run.is_some(),
                id: d.id,
                kind: d.kind,
                port: d.port,
                command_first: d.command_first,
            })
        }
        None => None,
    };
    let split = match &d.split {
        Some(p) => Some(Part {
            files: p.files.clone(),
            part: s.each.as_ref().and_then(|e| e["part"].as_u64()).unwrap_or(1),
            into: p.into,
            took: v.get::<crate::results::Took>(&(s.run.clone(), s.at))?.map(|t| t.files).unwrap_or_default(),
        }),
        None => None,
    };
    Ok(Ok(Work {
        attempt: Attempt { run: s.run.clone(), at: s.at, item: s.item, attempt: s.attempt },
        workflow: doing.run.name.clone(),
        name: s.name.clone(),
        kind: s.kind,
        command: d.run.clone(),
        setup: d.setup.clone(),
        env,
        image: filled["image"].as_str().map(str::to_owned).or(own.and_then(|d| d.lent.image)),
        size: s.size.unwrap_or(d.size),
        services: serde_json::from_value(filled["services"].take())?,
        keep: d.keep.clone(),
        take,
        cache: d.cache.clone(),
        split,
        door,
        cases: crate::results::to_repeat(v, &doing.run, s)?,
        secrets: match crate::entrusted::of_run(v, &doing.run)? {
            Some(all) => all.into_iter().map(|s| s.name).collect(),
            None => d.secrets.clone(),
        },
        prove: d.prove.clone(),
        // What policy no longer allows is out of reach at once, also for what was turned on before.
        reach: v.policy(&doing.run.place)?.of(&doing.reach()),
        contents: doing.run.contents.clone(),
        only: d.reuse.clone(),
        until: s.until.unwrap_or(u64::MAX),
        hold_until: s.hold.as_ref().map_or(0, |h| h.until),
    }))
}

operation!(Values: ValuesIn => ValuesOut, "machines.secrets", "Secrets for a step", "For the runner program: the values of the secrets of a step it holds, and proofs of who it is. They are never kept in an answer to a command.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineSecretsIn")]
pub struct ValuesIn {
    #[serde(flatten)]
    pub machine: SignedIn,
    pub attempt: Attempt,
    /// Only new proofs, for a step that is under way and was given the rest before.
    #[serde(default)]
    pub renew: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineSecrets")]
pub struct ValuesOut {
    pub values: BTreeMap<String, String>,
    /// Proofs of who the step is, by the environment variable that says in which file it finds each. Ask
    /// again every few minutes, because each lasts 10.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub proofs: BTreeMap<String, String>,
}
impl Query for Values {
    fn run(v: &View, i: ValuesIn) -> Result<ValuesOut, Fault> {
        v.as_system(WHY, |v| {
            let m = who(v, &i.machine)?;
            let s = v.get::<StepRun>(&(i.attempt.run.clone(), i.attempt.at, i.attempt.item))?;
            if s.and_then(|s| s.hold).is_none_or(|h| h.runner != m.id || h.until <= v.now()) {
                return Err(Fault::conflict("This step is no longer yours, so its secrets are not either."));
            }
            Ok(ValuesOut {
                values: if i.renew { BTreeMap::new() } else { crate::secrets::values(v, &i.attempt)? },
                proofs: crate::proofs::values(v, &i.attempt)?,
            })
        })
    }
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
/// The most addresses that a step names. More make no difference to what it may do.
const NAMED: usize = 20;

operation!(Renew: RenewIn => Renewed, "machines.renew", "Still working", "For the runner program: keeps its hold on a step, and learns whether to go on.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineRenewIn")]
pub struct RenewIn {
    #[serde(flatten)]
    pub machine: SignedIn,
    pub attempt: Attempt,
    /// An address outside that something in the step is about to be connected to. The machine says so before
    /// anything can come back from there, and does not connect it without an answer.
    #[serde(default)]
    pub reaches: Option<String>,
    /// Somebody typed in the workbench that it holds, or something was shown there, since the last time.
    #[serde(default)]
    pub used: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineRenewed")]
pub struct Renewed {
    /// If not, stop at once. The run was stopped or paused, or the step was given to another.
    pub go_on: bool,
    pub hold_until: u64,
    /// A workbench has to stop: send what is not pushed, and finish the step.
    #[serde(default)]
    pub close: bool,
}
/// How a step's page names what it could reach on a machine that does not shut it in.
const ANYWHERE: &str = "the network of its machine";

/// From here on its run may work with what someone outside wrote (ACC-14, G14).
fn connected(tx: &mut Tx, s: &mut StepRun, host: String) -> Result<(), Fault> {
    if PACKAGES.contains(&host.as_str()) {
        return Ok(());
    }
    if !tx.is_untrusted_run(&s.run)? {
        tx.mark_untrusted(&s.run);
    }
    if s.reached.len() < NAMED && !s.reached.contains(&host) && host.len() <= 253 {
        s.reached.push(host);
    }
    Ok(())
}
impl Command for Renew {
    fn run(tx: &mut Tx, i: RenewIn) -> Result<Renewed, Fault> {
        tx.as_system(WHY, |tx| {
            let mut m = who(tx, &i.machine)?;
            m.seen_at = tx.now();
            tx.put(&m)?;
            let a = &i.attempt;
            let gone = Renewed { go_on: false, hold_until: 0, close: false };
            let Some(mut s) = tx.get::<StepRun>(&(a.run.clone(), a.at, a.item))? else { return Ok(gone) };
            if s.state != StepState::Running {
                return Ok(gone);
            }
            match rules::lease::renew(&s.lease(), &m.id, a.attempt, tx.now(), HOLD) {
                Err(_) => Ok(gone),
                Ok(l) => {
                    let (since, client) = s.hold.take().map_or((0, None), |h| (h.since, h.client));
                    s.hold = Some(Hold { runner: l.holder, until: l.until, since, client });
                    // Where nothing shuts it in, nobody knows what it reaches.
                    let reaches = if crate::kinds::is_bare(&m) { Some(ANYWHERE.into()) } else { i.reaches };
                    if let Some(host) = reaches {
                        connected(tx, &mut s, host)?;
                    }
                    tx.put(&s)?;
                    let run = tx.get::<Run>(&a.run)?.filter(|r| r.behind.is_some());
                    let close = run.map(|r| crate::workbenches::beat(tx, &r, i.used)).transpose()?.unwrap_or(false);
                    Ok(Renewed { go_on: true, hold_until: l.until, close })
                }
            }
        })
    }
}

operation!(Finish: FinishIn => Finished, "machines.finish", "Finish step", "For the runner program: says how a step went. Only the current holder's answer counts.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineFinishIn")]
pub struct FinishIn {
    #[serde(flatten)]
    pub machine: SignedIn,
    pub attempt: Attempt,
    pub ok: bool,
    /// Read by later steps as `steps.id.output`. At most 64 KB.
    #[serde(default)]
    pub output: Value,
    /// Why it failed, in a sentence.
    #[serde(default)]
    pub note: String,
    /// It failed because the command said so, after it ran to its end.
    #[serde(default)]
    pub by_command: bool,
    /// The step's image and those of its services, as they were found.
    #[serde(default)]
    pub images: Vec<crate::origin::UsedImage>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineFinished")]
pub struct Finished {
    /// False if the step was no longer this machine's to finish.
    pub counted: bool,
}
impl Command for Finish {
    fn run(tx: &mut Tx, i: FinishIn) -> Result<Finished, Fault> {
        tx.as_system(WHY, |tx| {
            let m = who(tx, &i.machine)?;
            let a = &i.attempt;
            let s = tx.get::<StepRun>(&(a.run.clone(), a.at, a.item))?;
            // The hold may have run out without anyone else taking the step yet. The work is the
            // same, so a late result is as good, and nothing is done twice.
            let held = s.as_ref().and_then(|s| s.hold.as_ref()).is_some_and(|h| h.runner == m.id);
            if i.output.to_string().len() > crate::engine::OUTPUT {
                return Err(Fault::invalid("An output has at most 64 KB. Keep larger results as files."));
            }
            if !held {
                return Ok(Finished { counted: false });
            }
            // It may have ended before it was renewed for the first time.
            if crate::kinds::is_bare(&m)
                && let Some(mut s) = s
            {
                connected(tx, &mut s, ANYWHERE.into())?;
                tx.put(&s)?;
            }
            // The runner hides secrets as well. This does not depend on it.
            let doing = Doing::load(tx, &a.run)?;
            let Some(at) = doing.live(a) else { return Ok(Finished { counted: false }) };
            if doing.steps[at].kind == Kind::Agent {
                let note = crate::secrets::hidden(tx, &doing, at, &i.note)?;
                return Ok(Finished { counted: crate::engine::machine_done(tx, doing, at, a, i.ok, &note)? });
            }
            let hidden = crate::secrets::hidden(tx, &doing, at, &i.output.to_string())?;
            let output = serde_json::from_str(&hidden).unwrap_or(Value::String(hidden));
            let note = crate::secrets::hidden(tx, &doing, at, &i.note)?;
            crate::results::printed(tx, &doing, a, at)?;
            // Failing tests that someone set aside for now do not fail the step, if nothing else did.
            let aside = if i.ok || !i.by_command {
                None
            } else {
                let id = doing.steps[at].id.clone();
                crate::results::only_set_aside(tx, &doing, a, &id)?
            };
            let (ok, note) = match aside {
                Some(n) => (true, format!("Passed without counting {n} failed tests that are set aside.")),
                None => (i.ok, note),
            };
            let (ok, note) = match crate::results::repeated(tx, &doing.run, &doing.steps[at])? {
                Repeated::Failed(n) if ok && aside.is_none() => {
                    (false, format!("{n} recorded cases failed again, although the command said that it passed."))
                }
                Repeated::Missing(n) if ok && note.is_empty() => {
                    (true, format!("{n} cases that failed before were not tried again, so this check is weaker."))
                }
                _ => (ok, note),
            };
            // A step that Plumbline can no longer describe has lost its files or its commit.
            if ok && let Ok(did) = work(tx, &doing, at)? {
                crate::origin::state(tx, &doing, at, a, &did, &m.id, &i.images)?;
            }
            if ok && aside.is_none() {
                crate::reuse::remember(tx, &doing, at)?;
            }
            Ok(Finished { counted: finish_step(tx, a, ok, output, &note)? })
        })
    }
}
