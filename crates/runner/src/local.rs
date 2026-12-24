//! Running a workflow on a developer's own machine (CI-16): the same engine, the same containers and
//! the same steps as on a server, for the files of the folder as they are now, committed or not.
//!
//! The organization, the workflow and the run exist only in this process. Steps that would act in
//! Plumbline or call others say what they would do, as in a test of the workflow.

use crate::boxed::OnDisk;
use crate::client::{Server, Unanswered};
use crate::job::Here;
use crate::{Result, Trouble, While};
use access::members::Founder;
use files::store::Files;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault, Request, View};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::ScopedJoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use workflows::definition::{self, Definition, InputKind, Kind};
use workflows::engine::Attempt;
use workflows::kept;
use workflows::runners::SignedIn;
use workflows::vault::Vault;

const REALM: &str = "local";
type Answered<T> = std::result::Result<T, Unanswered>;

/// What to run, and with what.
#[derive(Default)]
pub struct Ask {
    /// The workflow's file.
    pub file: PathBuf,
    /// The commands to run, by their `id`. All if empty. The others say what they would do.
    pub only: Vec<String>,
    pub inputs: BTreeMap<String, String>,
    /// What starts it, with `kind`, and with `subject` and `data` if conditions read them.
    pub event: Option<Value>,
    /// Outputs of steps that are not to be done, by their `id`.
    pub results: BTreeMap<String, Value>,
    /// Where to put the files that steps keep.
    pub keep: Option<PathBuf>,
    pub at_once: usize,
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}
fn said(f: Fault) -> String {
    match f {
        Fault::Refused(r) => r.message,
        f => format!("Something is wrong inside Plumbline: {f:?}"),
    }
}
fn ask(engine: &Engine, actor: &Actor, op: &str, input: Value) -> std::result::Result<Value, Fault> {
    let r = Request { actor: actor.clone(), op: op.into(), input, key: None, expect: None, preview: false };
    engine.run(REALM, r, now()).map(|r| r.output)
}

/// The engine in this process, as a machine of one group sees it. Logs go to the screen.
struct Direct<'a> {
    engine: &'a Engine,
    me: SignedIn,
    screen: &'a Screen,
}
/// Whole lines of several steps at once, each with the name of its step when that changes.
#[derive(Default)]
struct Screen {
    names: Mutex<(BTreeMap<String, String>, String)>,
}
fn which(a: &Attempt) -> String {
    format!("{}/{}/{}", a.at, a.item, a.attempt)
}
impl Screen {
    fn starts(&self, a: &Attempt, name: &str) {
        self.names.lock().unwrap_or_else(PoisonError::into_inner).0.insert(which(a), name.to_owned());
    }
    fn show(&self, a: &Attempt, text: &str) {
        let mut all = self.names.lock().unwrap_or_else(PoisonError::into_inner);
        let name = all.0.get(&which(a)).cloned().unwrap_or_default();
        let mut out = std::io::stdout().lock();
        if all.1 != name {
            let _ = writeln!(out, "\n== {name}");
            all.1 = name;
        }
        let _ = write!(out, "{text}");
        if !text.ends_with('\n') {
            let _ = writeln!(out);
        }
    }
}

impl Server for Direct<'_> {
    fn call(&self, operation: &str, mut input: Value) -> Answered<Value> {
        input["machine"] = json!(self.me.machine);
        input["key"] = json!(self.me.key);
        if operation == "machines.say"
            && let Ok(a) = serde_json::from_value::<Attempt>(input["attempt"].clone())
        {
            self.screen.show(&a, input["text"].as_str().unwrap_or_default());
        }
        let answer =
            ask(self.engine, &Actor::nobody("api"), operation, input).map_err(|f| Unanswered::Refused(said(f)))?;
        if operation == "machines.take"
            && let Ok(a) = serde_json::from_value::<Attempt>(answer["work"]["attempt"].clone())
        {
            self.screen.starts(&a, answer["work"]["name"].as_str().unwrap_or_default());
        }
        Ok(answer)
    }
    fn send(&self, a: &Attempt, what: &[(&str, &str)], file: &Path) -> Answered<()> {
        let refused = |f| Unanswered::Refused(said(f));
        let what: BTreeMap<String, String> = what.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
        let files = |v: &View| Ok(v.service::<Files>()?.clone());
        let files = self.engine.look(REALM, Actor::nobody("api"), now(), files).map_err(refused)?.0;
        let mut from = fs::File::open(file).map_err(|e| Unanswered::Refused(e.to_string()))?;
        let kept = files.put(&mut from).map_err(refused)?;
        let (me, a) = (self.me.clone(), a.clone());
        let done = self.engine.act(REALM, "machines.send", Actor::nobody("api"), now(), move |tx| {
            let given = |name: &str| what.get(name).map(String::as_str).unwrap_or_default();
            if what.contains_key("cache") {
                return kept::save(tx, &me, &a, given("cache"), given("key"), &kept);
            }
            kept::keep(tx, &me, &a, given("name"), given("keep").parse().unwrap_or(usize::MAX), &kept)
        });
        done.map(|_| ()).map_err(refused)
    }
    fn fetch(&self, a: &Attempt, id: &str, to: &Path) -> Answered<()> {
        let look = |v: &View| {
            let f = kept::fetch(v, &self.me, a, id)?;
            v.service::<Files>()?.read(&f.hash)
        };
        let found = self.engine.look(REALM, Actor::nobody("api"), now(), look);
        let bytes = found.map_err(|f| Unanswered::Refused(said(f)))?.0;
        fs::write(to, bytes).map_err(|e| Unanswered::Refused(e.to_string()))
    }
}

/// The folder that a workflow's file belongs to, and the commit it is at if there is one.
pub fn code_of(file: &Path) -> Result<OnDisk> {
    let folder = fs::canonicalize(file).while_(format!("Opening {}", file.display()))?;
    let above = folder.parent().unwrap_or(Path::new("/"));
    let git = |args: &[&str]| {
        let done = Command::new("git").arg("-C").arg(above).args(args).output().ok().filter(|o| o.status.success());
        done.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let top = git(&["rev-parse", "--show-toplevel"]).ok_or_else(|| {
        let why = "is not in a Git repository. Steps get the files that Git knows or would add.";
        Trouble::Failed(format!("{} {why}", file.display()))
    })?;
    Ok(OnDisk { folder: top.into(), commit: git(&["rev-parse", "--verify", "--quiet", "HEAD"]) })
}

/// Runs the workflow and shows how it goes. Answers whether it succeeded.
pub fn run(here: &Here, folder: &Path, a: &Ask) -> Result<bool> {
    let shown = a.file.display();
    let text = fs::read_to_string(&a.file).while_(format!("Reading {shown}"))?;
    let failed = |what: &str| {
        let what = what.to_owned();
        move |f| Trouble::Failed(format!("{what}{}", said(f)))
    };

    let mut key = [0; 32];
    getrandom::fill(&mut key).map_err(|e| Trouble::Failed(e.to_string()))?;
    let vault = Vault::new(vec![key]).ok_or_else(|| "There is no key for secrets.".to_owned())?;
    let files = Files::directory(folder).while_("Making a folder for files")?;
    let engine = app::engine(Arc::new(MemStore::default()), files).with(vault);
    let boss = engine.system(REALM, "org.found", now(), |tx| {
        Ok(access::members::found(tx, "Local", "You", Founder::Token("0".repeat(64)))?.id.into())
    });
    let boss = boss.map_err(failed(""))?.output;
    let boss = Actor { in_person: true, ..Actor::member(boss.as_str().unwrap_or_default(), "local") };
    let must = |op: &str, input: Value| ask(&engine, &boss, op, input);

    definition::read(&text).map_err(|p| {
        let line = p.line.map_or(String::new(), |n| format!(", line {n}"));
        Trouble::Failed(format!("{shown}{line}: {}", p.message))
    })?;
    let w = must("workflows.save", json!({ "place": "org", "text": text })).map_err(failed(&format!("{shown}: ")))?;
    // With shared steps in their place.
    let saved = must("workflows.get", json!({ "workflow": w["id"] })).map_err(failed(""))?;
    let d: Definition = serde_json::from_value(saved["version"]["definition"].clone()).map_err(|e| e.to_string())?;
    let runs: Vec<_> = d.steps.iter().filter(|s| s.kind() == Kind::Command).collect();
    if let Some(id) = a.only.iter().find(|id| !runs.iter().any(|s| s.id == **id)) {
        let known: Vec<_> = runs.iter().map(|s| s.id.as_str()).collect();
        return Err(Trouble::Failed(format!("There is no command {id} here. There is {}.", known.join(", "))));
    }
    let done = |id: &String| (a.only.is_empty() || a.only.contains(id)) && !a.results.contains_key(id);
    // Only what is used, and from the environment, so that nothing here reads secrets of a server.
    let needed: BTreeSet<_> = runs.iter().filter(|s| done(&s.id)).flat_map(|s| &s.secrets).collect();
    for name in needed {
        let Some(value) = std::env::var(name).ok().filter(|v| !v.is_empty()) else {
            let why = format!("A step needs the secret {name}. Set {name} in your environment, to a value for trying.");
            return Err(Trouble::Failed(why));
        };
        must("secrets.set", json!({ "place": "org", "name": name, "value": value })).map_err(failed(""))?;
    }

    let mut steps: Map<String, Value> =
        runs.iter().filter(|s| done(&s.id)).map(|s| (s.id.clone(), json!("act"))).collect();
    // There is nothing here for them to act on.
    let acts = d.steps.iter().filter(|s| s.kind() == Kind::Act);
    steps.extend(acts.map(|s| (s.id.clone(), json!("say"))));
    steps.extend(a.results.iter().map(|(id, v)| (id.clone(), json!({ "output": v }))));
    let mut input = json!({ "workflow": w["id"], "steps": steps, "inputs": inputs(&d, &a.inputs) });
    if let Some(e) = &a.event {
        input["event"] = json!({ "sample": e });
    }
    // Before the run, which would fail if nobody could do a step.
    let groups: BTreeSet<String> = runs.iter().map(|s| s.machines.clone().unwrap_or_default()).collect();
    let screen = Screen::default();
    let mut machines = Vec::new();
    for group in groups {
        let key = crate::random()?;
        let machine = json!({ "place": "org", "name": "here", "group": group, "hash": sha256_hex(key.as_bytes()) });
        let machine = must("machines.add", machine).map_err(failed(""))?["id"].as_str().unwrap_or_default().to_owned();
        machines.push(Direct { engine: &engine, me: SignedIn { machine, key }, screen: &screen });
    }
    let run = must("workflows.try", input).map_err(failed(""))?["id"].clone();

    let look = || must("runs.get", json!({ "run": run })).map_err(failed(""));
    let over = |r: &Value| !r["run"]["ended_at"].is_null();
    let doing: Vec<_> = machines.iter().map(|_| Mutex::new(Vec::new())).collect();
    let mut shown_already = BTreeSet::new();
    let stop = AtomicBool::new(false);
    let (stop, look) = (&stop, &look);
    let end = std::thread::scope(|s| {
        let all: Vec<_> = machines
            .iter()
            .zip(&doing)
            .flat_map(|(m, doing)| (0..a.at_once.max(1)).map(move |_| (m, doing)))
            .map(|(m, doing)| s.spawn(|| crate::turns(here, m, doing, &|| !stop.load(Relaxed), &|_| ())))
            .collect();
        let mut watch = || -> Result<Value> {
            loop {
                while tick(&engine).map_err(failed(""))? {}
                let r = look()?;
                report(&r, &mut shown_already);
                // One that takes work ends early only if something is wrong.
                if over(&r) || all.iter().any(ScopedJoinHandle::is_finished) {
                    return Ok(r);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        };
        let end = watch();
        stop.store(true, Relaxed);
        for t in all {
            t.join().unwrap_or_else(|_| Err(Trouble::Failed("The runner has a defect.".into())))?;
        }
        end
    })?;
    if let Some(to) = &a.keep {
        keep(&engine, &boss, &run, to)?;
    }
    let ok = end["run"]["state"] == "succeeded";
    println!("\n{}", if ok { "Succeeded." } else { "Failed." });
    Ok(ok)
}

/// What a server does by itself all the time.
fn tick(engine: &Engine) -> std::result::Result<bool, Fault> {
    let mut did = false;
    let kinds: Vec<&str> = engine.registry().timers.keys().copied().collect();
    for kind in kinds {
        did |= engine.ring(REALM, kind, now())?;
    }
    for work in engine.registry().workers.values() {
        did |= work(engine, REALM, now())?;
    }
    Ok(did)
}

/// Each as the kind of value that the workflow asks for.
fn inputs(d: &definition::Definition, given: &BTreeMap<String, String>) -> Value {
    let kind = |name: &str| d.inputs.iter().find(|i| i.name == name).map(|i| i.kind);
    let value = |name: &str, text: &str| match kind(name) {
        Some(InputKind::Number | InputKind::YesNo) => serde_json::from_str(text).unwrap_or_else(|_| text.into()),
        _ => Value::from(text),
    };
    given.iter().map(|(k, v)| (k.clone(), value(k, v))).collect::<Map<_, _>>().into()
}

/// Says how each step ended, once.
fn report(r: &Value, already: &mut BTreeSet<String>) {
    for s in r["steps"].as_array().into_iter().flatten() {
        let key = format!("{}/{}", s["at"], s["item"]);
        if s["ended_at"].is_null() && s["state"] != "skipped" || !already.insert(key) {
            continue;
        }
        let (name, note) = (s["name"].as_str().unwrap_or_default(), s["note"].as_str().unwrap_or_default());
        let state = match s["state"].as_str() {
            _ if !s["would"].is_null() && s["state"] == "succeeded" => "not done",
            Some(state) => state,
            None => "",
        };
        println!("\n-- {name}: {state}{}{note}", if note.is_empty() { "" } else { ". " });
        if !s["would"].is_null() {
            let what = serde_json::to_string_pretty(&s["would"]["what"]).unwrap_or_default();
            println!("{what}");
        }
    }
}

/// Copies what the steps kept to a folder: `step/path`, or `step/item/path` for one of several.
fn keep(engine: &Engine, boss: &Actor, run: &Value, to: &Path) -> Result<()> {
    let failed = |f| Trouble::Failed(said(f));
    let all = ask(engine, boss, "runs.files", json!({ "run": run })).map_err(failed)?;
    for f in all["items"].as_array().into_iter().flatten() {
        let (step, name) = (f["step"].as_str().unwrap_or_default(), f["name"].as_str().unwrap_or_default());
        let item = f["item"].as_u64().filter(|n| *n > 0).map_or(String::new(), |n| format!("{n}/"));
        let doing = format!("Keeping {name}");
        // A step chose the name, so it must not lead out of the folder.
        let plain = Path::new(name).components().all(|c| matches!(c, std::path::Component::Normal(_)));
        if !plain {
            return Err(Trouble::Failed(format!("{doing}: this is not a name inside the folder.")));
        }
        let at = to.join(step).join(item + name);
        fs::create_dir_all(at.parent().unwrap_or(to)).while_(&doing)?;
        let hash = f["hash"].as_str().unwrap_or_default();
        let read = |v: &View| v.service::<Files>()?.read(hash);
        let bytes = engine.look(REALM, boss.clone(), now(), read).map_err(failed)?.0;
        fs::write(&at, bytes).while_(&doing)?;
        println!("Kept {}", at.display());
    }
    Ok(())
}
