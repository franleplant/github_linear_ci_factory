//! Files that steps leave behind (CI-10), and those that make the next run faster (CI-4). Machines send
//! and fetch them, so every function here runs as the system for a machine that proved who it is.

use crate::engine::{Attempt, Doing};
use crate::model::*;
use crate::ops::operation;
use crate::runners::{SignedIn, WHY, who};
use files::File;
use files::store::Kept;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const DAY: u64 = 86_400_000;
/// Rings when a kept file has reached its age.
pub const EXPIRE: &str = "workflows.expire";
/// The most files one attempt can leave behind.
const MOST: usize = 2000;
/// How long a cache is kept after it was last used.
const UNUSED: u64 = 14 * DAY;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<List>().query::<FindCache>().timer(EXPIRE, on_expire)
}

/// A file that a step left behind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Artifact {
    /// Also the identifier to download it with.
    pub file: String,
    pub run: String,
    pub at: u64,
    pub item: u64,
    pub attempt: u64,
    pub step: String,
    pub place: Scope,
    /// Its path in the step's folder.
    pub name: String,
    pub media: String,
    pub size: u64,
    pub hash: String,
    /// What wrote it, such as `junit`, for files that can be read as results.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Whether that says something about the `code` or only about a `model` of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// When it is removed.
    pub until: u64,
}
impl Record for Artifact {
    const TABLE: &'static str = "artifact";
    type Key = (String, u64, u64, String);
    fn key(&self) -> Self::Key {
        (self.run.clone(), self.at, self.item, self.name.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// Files that a later run can start from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Cache {
    pub place: Scope,
    pub name: String,
    /// Made of the contents of the files it depends on, and of the image.
    pub key: String,
    /// Whether a run that worked with untrusted content wrote it. Trusted runs never read those,
    /// because someone could leave something in one for them (ACC-14).
    pub untrusted: bool,
    pub file: String,
    pub size: u64,
    pub made_at: u64,
    pub used_at: u64,
}
impl Record for Cache {
    const TABLE: &'static str = "step_cache";
    type Key = (String, String, bool, String);
    fn key(&self) -> Self::Key {
        (self.place.0.clone(), self.name.clone(), self.untrusted, self.key.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("newest", (&self.place.0, &self.name, self.untrusted, u64::MAX - self.made_at))]
    }
}

/// The step this machine holds now.
fn held(v: &View, machine: &SignedIn, a: &Attempt) -> Result<(Doing, usize), Fault> {
    let m = who(v, machine)?;
    let doing = Doing::named(v, a)?;
    match doing.live(a).filter(|i| doing.steps[*i].hold.as_ref().is_some_and(|h| h.runner == m.id)) {
        Some(i) => Ok((doing, i)),
        None => Err(Fault::conflict("This step is no longer yours.")),
    }
}
/// Refuses a machine before any bytes are taken from it.
pub fn may_send(v: &View, machine: &SignedIn, a: &Attempt) -> Result<(), Fault> {
    v.as_system(WHY, |v| held(v, machine, a).map(|_| ()))
}

/// What a run keeps belongs to who answers for its workflow, and says which run it was.
fn by_run(doing: &Doing) -> Author {
    Author { member: doing.workflow.owner.clone(), client: None, run: Some(doing.run.id.clone()) }
}
pub(crate) fn file(tx: &mut Tx, place: &Scope, name: &str, kept: &Kept, by: Author) -> Result<String, Fault> {
    let id = tx.new_id();
    let name = name.rsplit('/').next().unwrap_or(name).to_owned();
    tx.put(&File {
        id: id.clone(),
        place: place.clone(),
        name,
        media: kept.media.clone(),
        size: kept.size,
        hash: kept.hash.clone(),
        by,
        at: tx.now(),
    })?;
    Ok(id)
}

/// Keeps a file that a step left behind. `name` is its path in the step's folder.
pub fn keep(
    tx: &mut Tx,
    machine: &SignedIn,
    a: &Attempt,
    name: &str,
    which: usize,
    kept: &Kept,
) -> Result<Value, Fault> {
    tx.as_system(WHY, |tx| {
        let (doing, i) = held(tx, machine, a)?;
        let Some(asked) = doing.step(i)?.keep.get(which) else {
            return Err(Fault::invalid("This step does not keep such a file."));
        };
        let bad = |p: &str| p.is_empty() || p == "." || p == "..";
        if name.len() > 1000 || name.split('/').any(bad) || name.chars().any(char::is_control) {
            return Err(Fault::invalid("A file's name is its path inside the step's folder."));
        }
        if tx.list::<Artifact>(&(&a.run, a.at, a.item), None, MOST)?.items.len() >= MOST {
            return Err(Fault::invalid(format!("A step can keep {MOST} files. Pack them into one.")));
        }
        let by = by_run(&doing);
        let artifact = Artifact {
            file: file(tx, &doing.run.place, name, kept, by)?,
            run: a.run.clone(),
            at: a.at,
            item: a.item,
            attempt: a.attempt,
            step: doing.steps[i].id.clone(),
            place: doing.run.place.clone(),
            name: name.to_owned(),
            media: kept.media.clone(),
            size: kept.size,
            hash: kept.hash.clone(),
            format: asked.format.clone(),
            about: asked.about.clone(),
            until: tx.now() + asked.days.unwrap_or(30) * DAY,
        };
        // From an earlier attempt.
        if let Some(old) = tx.get::<Artifact>(&artifact.key())? {
            files::remove(tx, &old.file)?;
        }
        tx.put(&artifact)?;
        let what = json!({ "run": artifact.run, "at": artifact.at, "item": artifact.item, "name": artifact.name });
        tx.at(EXPIRE, &artifact.place, json!({ "artifact": what }), artifact.until)?;
        if artifact.format.as_deref() == Some("junit") {
            crate::results::kept(tx, &doing, a, &artifact.step, name, &kept.hash)?;
        }
        Ok(serde_json::to_value(&artifact)?)
    })
}

/// Keeps what a workbench has that is not pushed.
pub fn unpushed(tx: &mut Tx, machine: &SignedIn, a: &Attempt, kept: &Kept) -> Result<Value, Fault> {
    tx.as_system(WHY, |tx| {
        let (doing, _) = held(tx, machine, a)?;
        crate::workbenches::keep(tx, &doing.run, kept)
    })
}

/// Saves a cache. The first of a key stays, because a key says exactly what is in it.
pub fn save(tx: &mut Tx, machine: &SignedIn, a: &Attempt, name: &str, key: &str, kept: &Kept) -> Result<Value, Fault> {
    tx.as_system(WHY, |tx| {
        let (doing, i) = held(tx, machine, a)?;
        if !doing.step(i)?.cache.iter().any(|c| c.name == name) || key.len() != 64 {
            return Err(Fault::invalid("This step has no such cache."));
        }
        let untrusted = doing.run.untrusted || tx.is_untrusted_run(&doing.run.id)?;
        let place = doing.run.place.clone();
        if tx.get::<Cache>(&(place.0.clone(), name.to_owned(), untrusted, key.to_owned()))?.is_none() {
            let c = Cache {
                file: file(tx, &place, &format!("{name}.tar"), kept, by_run(&doing))?,
                place: place.clone(),
                name: name.to_owned(),
                key: key.to_owned(),
                untrusted,
                size: kept.size,
                made_at: tx.now(),
                used_at: tx.now(),
            };
            tx.put(&c)?;
            expire_cache(tx, &c)?;
        }
        Ok(Value::Null)
    })
}
fn expire_cache(tx: &mut Tx, c: &Cache) -> Result<(), Fault> {
    tx.at(EXPIRE, &c.place, json!({ "cache": c.key() }), c.used_at + UNUSED).map(|_| ())
}

fn on_expire(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let what = &payload["artifact"];
    if what.is_object() {
        let key = (
            text(&what["run"]),
            what["at"].as_u64().unwrap_or(0),
            what["item"].as_u64().unwrap_or(0),
            text(&what["name"]),
        );
        // A later attempt may have put a newer one in its place.
        if let Some(mut a) = tx.get::<Artifact>(&key)?.filter(|a| a.until <= tx.now()) {
            // Going back to an earlier deployment needs its files again.
            let run = tx.get::<Run>(&a.run)?;
            if run.map(|r| crate::deploy::needs_files_of(tx, &r)).transpose()? == Some(true) {
                a.until = tx.now() + 7 * DAY;
                tx.put(&a)?;
                tx.at(EXPIRE, &a.place, payload.clone(), a.until)?;
                return Ok(());
            }
            files::remove(tx, &a.file)?;
            tx.remove(&a)?;
        }
        return Ok(());
    }
    let key: <Cache as Record>::Key = serde_json::from_value(payload["cache"].clone())?;
    if let Some(c) = tx.get::<Cache>(&key)? {
        if c.used_at + UNUSED <= tx.now() {
            files::remove(tx, &c.file)?;
            tx.remove(&c)?;
        } else {
            expire_cache(tx, &c)?;
        }
    }
    Ok(())
}

operation!(FindCache: FindIn => Found, "machines.cache", "Find cache", "For the runner program: the cache to start a step from, and whether it is exactly the one asked for.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineCacheIn")]
pub struct FindIn {
    #[serde(flatten)]
    pub machine: SignedIn,
    pub attempt: Attempt,
    pub name: String,
    /// The key of the cache it would like. `key` is the machine's own.
    pub wanted: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineCache")]
pub struct Found {
    /// To download with the machine's key.
    pub file: Option<String>,
    /// Not made again if so.
    pub exact: bool,
}
impl Query for FindCache {
    fn run(v: &View, i: FindIn) -> Result<Found, Fault> {
        v.as_system(WHY, |v| {
            let (doing, _) = held(v, &i.machine, &i.attempt)?;
            let place = doing.run.place.0.clone();
            let untrusted = doing.run.untrusted || v.is_untrusted_run(&doing.run.id)?;
            // An untrusted run may read what trusted ones made, and never the other way round.
            let kinds = if untrusted { &[true, false][..] } else { &[false] };
            for from in kinds {
                if let Some(c) = v.get::<Cache>(&(place.clone(), i.name.clone(), *from, i.wanted.clone()))? {
                    return Ok(Found { file: Some(c.file), exact: *from == untrusted });
                }
            }
            for from in kinds {
                // The newest one is usually a good start.
                if let Some(c) = v.by::<Cache>("newest", &(&place, &i.name, *from), None, 1)?.items.pop() {
                    return Ok(Found { file: Some(c.file), exact: false });
                }
            }
            Ok(Found { file: None, exact: false })
        })
    }
}

/// Where the bytes are of a file that a step takes from an earlier one, or of its cache.
pub fn fetch(v: &View, machine: &SignedIn, a: &Attempt, id: &str) -> Result<File, Fault> {
    v.as_system(WHY, |v| {
        let (doing, _) = held(v, machine, a)?;
        let missing = || Fault::not_found("such file");
        if let Some(b) = &doing.run.behind
            && crate::workbenches::unpushed(v, &b.door)?.as_deref() == Some(id)
        {
            return v.get::<File>(&id.to_owned())?.ok_or_else(missing);
        }
        let f = v.get::<File>(&id.to_owned())?.filter(|f| f.place == doing.run.place).ok_or_else(missing)?;
        let of_run = crate::reuse::for_steps(v, &doing.run)?.iter().any(|x| x.file == id);
        let untrusted = doing.run.untrusted || v.is_untrusted_run(&doing.run.id)?;
        let is_cache = |c: &Cache| c.file == id && (untrusted || !c.untrusted);
        if of_run || v.list::<Cache>(&(&f.place.0,), None, usize::MAX)?.items.iter().any(is_cache) {
            Ok(f)
        } else {
            Err(missing())
        }
    })
}

operation!(List: ListIn => Page<Artifact>, "runs.files", "Files of a run", "The files that the steps of a run left behind, and until when each is kept.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunFilesIn")]
pub struct ListIn {
    pub run: String,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Artifact>, Fault> {
        let r = v.get::<Run>(&i.run)?.ok_or_else(|| Fault::not_found("such run"))?;
        crate::ops::may_know(v, &r.id)?;
        let mut page = v.list::<Artifact>(&(&r.id,), i.after.as_deref(), 200)?;
        if page.next.is_none() {
            // Those of steps whose results it took from another run.
            page.items.extend(crate::reuse::of_run(v, &r.id)?.into_iter().filter(|a| a.run != r.id));
        }
        Ok(page)
    }
}
