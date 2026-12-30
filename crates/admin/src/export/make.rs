use super::archive::{END, room};
use super::contents::{Batch, Contents, For, Held, Names};
use super::model::*;
use ::files::store::Files;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

pub const MAKE: &str = "exports.make";
pub const BEGIN: &str = "exports.begin";
pub const FORGET: &str = "exports.forget";

const HOLD: u64 = 5 * 60_000;
/// How long an export can be downloaded.
pub(crate) const KEPT: u64 = 7 * 24 * 3_600_000;
/// Between telling the members and beginning, for an export with private conversations.
pub(crate) const NOTICE: u64 = 24 * 3_600_000;
/// Records in one file of the archive, and in one step.
const LINES: usize = 500;
/// How often one step is tried.
const TRIES: u64 = 5;

/// Where it has got to.
#[derive(Default, Serialize, Deserialize)]
struct Step {
    export: String,
    /// Which kind of record. After the last come what happened, and then what describes it all.
    kind: usize,
    after: Option<String>,
    /// How many files this kind has so far.
    file: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Outcome {
    Made {
        entries: Vec<Entry>,
        /// The folder, and how many records are new in it.
        records: Option<(String, u64)>,
        missing: u64,
        /// What to do next. Nothing if that was all.
        next: Option<(usize, Option<String>, u64)>,
    },
    Failed(String),
}

/// What happened, as it is in the archive.
#[derive(Serialize, JsonSchema)]
struct Happening {
    /// Its position in the log. Everything one action did has the same.
    position: u64,
    /// Milliseconds since 1970.
    at: u64,
    /// Who did it. Empty if Plumbline did it by itself.
    member: String,
    /// The access token or connected program it was done through.
    client: Option<String>,
    run: Option<String>,
    /// `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`.
    route: String,
    /// What kind of event, such as `ticket.closed`.
    event: String,
    /// What it happened to, such as `ticket:k3f9`.
    subject: String,
    /// The place it belongs to, such as `team:core`.
    place: String,
    data: Value,
}

pub(super) fn start(tx: &mut Tx, e: &mut Export) -> Result<(), Fault> {
    e.state = State::Making;
    e.position = tx.position()?;
    tx.put(e)?;
    tx.emit(&e.place(), &e.subject(), &Began::from(&*e))?;
    go_on(tx, e, Step { export: e.id.clone(), ..Step::default() })
}
fn go_on(tx: &mut Tx, e: &Export, s: Step) -> Result<(), Fault> {
    tx.effect(MAKE, &e.place(), serde_json::to_value(s)?, 0).map(drop)
}
/// The day after it was announced has passed.
pub fn begin(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["export"].as_str().unwrap_or_default().to_owned();
    let Some(mut e) = tx.get::<Export>(&id)? else { return Ok(()) };
    if matches!(e.state, State::Announced { .. }) { start(tx, &mut e) } else { Ok(()) }
}
/// It could be downloaded long enough.
pub fn forget(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["export"].as_str().unwrap_or_default().to_owned();
    let Some(mut e) = tx.get::<Export>(&id)? else { return Ok(()) };
    if !matches!(e.state, State::Ready { .. }) {
        return Ok(());
    }
    e.state = State::Expired;
    drop_parts(tx, &mut e)?;
    tx.put(&e)
}
/// Its pieces go from the file store once nothing names them.
pub(super) fn drop_parts(tx: &mut Tx, e: &mut Export) -> Result<(), Fault> {
    for p in tx.list::<Part>(&(&e.id,), None, usize::MAX)?.items {
        tx.remove(&p)?;
    }
    e.parts = 0;
    Ok(())
}

pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(effect) = engine.take_effect(realm, MAKE, "exports", HOLD, now)? else { return Ok(false) };
    let s: Step = serde_json::from_value(effect.payload.clone())?;
    let find = |v: &View| {
        let e = v.as_system("which export to go on with", |v| v.get::<Export>(&s.export))?;
        Ok(e.filter(|e| e.state == State::Making))
    };
    let outcome = match engine.look(realm, Actor::nobody("system"), now, find)?.0 {
        None => Value::Null,
        Some(e) => {
            // As whoever asked for it, with what they may see now.
            let made = engine.look(realm, Actor::member(&e.by.member, "system"), now, |v| step(v, &e, &s));
            serde_json::to_value(match made {
                Ok((made, _)) => made,
                Err(Fault::Refused(r)) => Outcome::Failed(r.message),
                // Then it is taken up again when the hold runs out.
                Err(other) if effect.attempts < TRIES => return Err(other),
                Err(_) => Outcome::Failed("Something in it could not be read. Try again later.".into()),
            })?
        }
    };
    engine.finish_effect(realm, &effect, outcome, now).map(|_| true)
}

pub fn on_made(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let s: Step = serde_json::from_value(payload.clone())?;
    let Some(mut e) = tx.get::<Export>(&s.export)?.filter(|e| e.state == State::Making) else { return Ok(()) };
    let (entries, records, missing, next) = match serde_json::from_value::<Option<Outcome>>(result.clone())? {
        None => return Ok(()),
        Some(Outcome::Failed(why)) => {
            e.state = State::Failed { why };
            drop_parts(tx, &mut e)?;
            tx.put(&e)?;
            return tx.emit(&e.place(), &e.subject(), &Finished::from(&e));
        }
        Some(Outcome::Made { entries, records, missing, next }) => (entries, records, missing, next),
    };
    e.files += entries.iter().filter(|x| !x.path.ends_with('/')).count() as u64;
    e.size += entries.iter().map(room).sum::<u64>();
    e.missing += missing;
    if let Some((name, n)) = records {
        *e.records.entry(name).or_default() += n;
    }
    if !entries.is_empty() {
        tx.put(&Part { export: e.id.clone(), by: e.by.member.clone(), n: e.parts, entries })?;
        e.parts += 1;
    }
    if let Some((kind, after, file)) = next {
        tx.put(&e)?;
        return go_on(tx, &e, Step { export: e.id.clone(), kind, after, file });
    }
    let until = tx.now() + KEPT;
    e.size += END;
    e.made_at = Some(tx.now());
    e.state = State::Ready { until };
    tx.put(&e)?;
    tx.at(FORGET, &e.place(), json!({ "export": e.id }), until)?;
    tx.emit(&e.place(), &e.subject(), &Finished::from(&e))
}

/// Keeps what goes into the archive.
struct Keeping<'a> {
    files: &'a Files,
    entries: Vec<Entry>,
    /// The paths of what was not there.
    missing: Vec<String>,
}
impl Keeping<'_> {
    fn text(&mut self, path: String, text: &str) -> Result<(), Fault> {
        let kept = self.files.put(&mut text.as_bytes())?;
        self.entries.push(Entry { path, hash: kept.hash, size: kept.size });
        Ok(())
    }
    fn add(&mut self, h: Held) -> Result<(), Fault> {
        match h {
            Held::Made { path, text } => self.text(path, &text)?,
            Held::Folder(path) => self.entries.push(Entry { path: format!("{path}/"), hash: String::new(), size: 0 }),
            Held::Kept { path, hash } => match self.files.open(&hash) {
                Ok(c) => self.entries.push(Entry { path, size: c.size(), hash }),
                Err(Fault::Store(e)) => return Err(Fault::Store(e)),
                Err(_) => self.missing.push(path),
            },
        }
        Ok(())
    }
}

/// Everybody's own things stay theirs, also in an export of the whole organization.
fn admin(v: &View, e: &Export) -> Result<(), Fault> {
    match e.of {
        Of::Organization => super::ops::may_export_all(v),
        Of::Mine => v.require(&Scope::member(&e.by.member), Level::Read),
    }
}

fn step(v: &View, e: &Export, s: &Step) -> Result<Outcome, Fault> {
    admin(v, e)?;
    let contents = v.service::<Contents>()?;
    let mut to = Keeping { files: v.service::<Files>()?, entries: Vec::new(), missing: Vec::new() };
    let after = s.after.as_deref();
    let (name, mut b) = match contents.kinds.get(s.kind) {
        Some(k) => (k.name, (k.read)(v, &For::from(e), after, LINES)?),
        None if s.kind == contents.kinds.len() => (HISTORY, history(v, e, after)?),
        None => {
            describe(v, e, contents, &mut to)?;
            return Ok(Outcome::Made { entries: to.entries, records: None, missing: 0, next: None });
        }
    };
    let whole = e.of == Of::Organization;
    let asked = rules::export::Asked { whole, announced: whole && e.private };
    let mut names = Names { view: v, asked, contents, known: BTreeMap::new() };
    b.lines.iter_mut().try_for_each(|l| names.clean(l))?;
    let mut file = s.file;
    let count = b.lines.len() as u64;
    if count > 0 {
        file += 1;
        let mut text = String::new();
        for l in &b.lines {
            let _ = writeln!(text, "{l}");
        }
        to.text(format!("{name}/{file:04}.jsonl"), &text)?;
    }
    for h in b.held {
        to.add(h)?;
    }
    let missing = std::mem::take(&mut to.missing);
    if !missing.is_empty() {
        let text: String = missing.iter().map(|p| format!("{p}\n")).collect();
        to.text(format!("not-found/{name}-{file:04}.txt"), &text)?;
    }
    let next = if b.next.is_some() { (s.kind, b.next, file) } else { (s.kind + 1, None, 0) };
    let records = Some((name.to_owned(), count));
    Ok(Outcome::Made { entries: to.entries, records, missing: missing.len() as u64, next: Some(next) })
}

const HISTORY: &str = "history";
fn history(v: &View, e: &Export, after: Option<&str>) -> Result<Batch, Fault> {
    let from = after.and_then(|a| a.parse().ok()).unwrap_or(0);
    let limit = usize::try_from(e.position.saturating_sub(from)).unwrap_or(LINES).min(LINES);
    if limit == 0 {
        return Ok(Batch { lines: vec![], held: vec![], next: None });
    }
    let (all, at) = if e.private {
        v.as_system("announced to everyone", |v| v.events(from, limit))?
    } else {
        v.events(from, limit)?
    };
    let theirs = |place: &Scope| place.0.strip_prefix("member:").is_some_and(|m| m != e.by.member);
    let mut lines = Vec::new();
    for h in all {
        if theirs(&h.event.scope) || (e.of == Of::Mine && h.actor.member != e.by.member) {
            continue;
        }
        let Author { member, client, run } = h.actor.author();
        let Event { kind, subject, scope, data, .. } = h.event;
        let route = h.actor.route;
        let line = Happening {
            position: h.seq,
            at: h.at,
            member,
            client,
            run,
            route,
            event: kind,
            subject,
            place: scope.0,
            data,
        };
        lines.push(serde_json::to_value(line)?);
    }
    Ok(Batch { lines, held: vec![], next: (at > from && at < e.position).then(|| at.to_string()) })
}

/// What explains the rest: which folder has what, what each field means, what is not in it, and
/// the sums to check it with.
fn describe(v: &View, e: &Export, contents: &Contents, to: &mut Keeping) -> Result<(), Fault> {
    let mut readme = String::from(README);
    let _ = writeln!(readme, "\n## What is in it\n");
    let of = |n: u64| if n == 1 { "1 record".into() } else { format!("{n} records") };
    let mut there = |name: &str, about: &str| {
        let n = e.records.get(name).copied().unwrap_or(0);
        if n > 0 {
            let _ = writeln!(readme, "- `{name}`: {about} {}.", of(n));
        }
        n > 0
    };
    let mut schemas = Vec::new();
    for k in &contents.kinds {
        if there(k.name, k.about) {
            schemas.push((k.name, serde_json::to_string_pretty(&k.schema)?));
        }
    }
    if there(HISTORY, "Everything that happened, in order, with who did it.") {
        schemas.push((HISTORY, serde_json::to_string_pretty(&schemars::schema_for!(Happening))?));
    }
    let _ = writeln!(readme, "\n## What is not in it\n");
    match (e.of, e.private) {
        (Of::Mine, _) => readme += "- What others wrote, and anything you could not read when it was made.\n",
        (Of::Organization, false) => {
            readme += "- Private channels and direct messages that whoever asked for it is not in. An export can have them if it is announced to everyone first.\n";
        }
        (Of::Organization, true) => {}
    }
    if e.of == Of::Organization {
        readme += "- What is only someone's own, such as drafts and what they were notified of. Each person can export that.\n";
    }
    let reasons: BTreeSet<&str> = contents.left_out.iter().map(|(_, why)| *why).filter(|w| !w.is_empty()).collect();
    for why in reasons {
        let _ = writeln!(readme, "- {why}");
    }
    if e.missing > 0 {
        let _ = writeln!(readme, "- {} files that could not be found. `not-found` has their names.", e.missing);
    }
    for (name, schema) in schemas {
        to.text(format!("schemas/{name}.schema.json"), &schema)?;
    }
    to.text("README.md".into(), &readme)?;
    let mut sums = String::new();
    let mut sum = |x: &Entry| {
        if !x.path.ends_with('/') {
            let _ = writeln!(sums, "{}  {}", x.hash, x.path);
        }
    };
    let mut after = None;
    loop {
        let page = v.list::<Part>(&(&e.id,), after.as_deref(), 100)?;
        page.items.iter().flat_map(|p| &p.entries).for_each(&mut sum);
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    to.entries.iter().for_each(sum);
    to.text("SHA256SUMS".into(), &sums)
}

const README: &str = "\
# An export from Plumbline

Everything here is in open formats:

- A folder has the records of one kind in `.jsonl` files: one record on each line, as JSON, in UTF-8. `schemas` says what each field means, as JSON Schema (draft 2020-12).
- `repositories` has a folder for each repository, as Git keeps it. `git clone repositories/NAME.git` gives a working copy with all branches, tags and history.
- `files` has what was uploaded or made by runs, in a folder named after the file's identifier in the records.
- `SHA256SUMS` is for checking that everything arrived: run `sha256sum --check SHA256SUMS` in this folder.

Times are in milliseconds since 1970, in UTC. Where a field says `ticket:k3f9` or `member:ab12`, it means the record with that identifier. Where it says `hidden`, there is something that whoever asked for this export could not see.
";
