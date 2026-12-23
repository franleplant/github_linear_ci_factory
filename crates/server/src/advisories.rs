//! Published vulnerabilities, and the licenses of packages (CODE-14).
//!
//! All that is published about an ecosystem is fetched and kept here, instead of asking about
//! single packages, so nobody outside learns what an organization uses. After the first time only
//! what changed is fetched. Licenses that lock files do not give are asked for where the packages
//! come from, which the tools that install them do as well.

use crate::now;
use code::parts::{self, Compared, Licenses, Published, Stand};
use kernel::{Actor, Engine, Fault};
use network::Reading;
use packages::advisory::{self, Advisory};
use packages::{Ecosystem, licenses};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Duration;

/// Where they are published for everyone, by the project that keeps the format.
pub const PUBLIC: &str = "https://osv-vulnerabilities.storage.googleapis.com";
/// How often it is asked what is new, and how soon again if that did not work.
const EVERY: u64 = 3_600_000;
const AGAIN: u64 = 5 * 60_000;
/// If more changed than this, everything is fetched again, which takes fewer requests.
const MANY: usize = 2_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// An address with the same files as [`PUBLIC`].
    Address(String),
    /// A folder with the same files, for a server without a way to the internet.
    Folder(PathBuf),
    Nowhere,
}
impl Place {
    /// Place the setting `ADVISORIES`.
    pub fn setting(s: Option<&str>) -> Self {
        match s {
            None => Place::Address(PUBLIC.into()),
            Some("off") => Place::Nowhere,
            Some(s) if s.starts_with("https://") || s.starts_with("http://") => {
                Place::Address(s.trim_end_matches('/').into())
            }
            Some(folder) => Place::Folder(folder.into()),
        }
    }
}

/// How far one ecosystem is known, at the start of its file.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Known {
    at: u64,
    /// The time of the latest change that is in it, as the other side writes it.
    newest: String,
}
struct Kept {
    known: Known,
    file: File,
    /// Where the lines about each package start, by the hash of its name.
    lines: Vec<(u64, u64)>,
}
fn hash(name: &str) -> u64 {
    let mut h = DefaultHasher::new();
    name.hash(&mut h);
    h.finish()
}
impl Kept {
    /// One line for each advisory: the package, a tab, and the rest.
    fn open(at: &Path) -> io::Result<Self> {
        let mut r = BufReader::new(File::open(at)?);
        let mut line = Vec::new();
        let mut place = r.read_until(b'\n', &mut line)? as u64;
        let known = serde_json::from_slice(&line)?;
        let mut lines = Vec::new();
        loop {
            line.clear();
            let n = r.read_until(b'\n', &mut line)? as u64;
            if n == 0 {
                break;
            }
            let name = line.split(|b| *b == b'\t').next().unwrap_or_default();
            lines.push((hash(&String::from_utf8_lossy(name)), place));
            place += n;
        }
        lines.sort_unstable();
        Ok(Kept { known, file: r.into_inner(), lines })
    }
    fn about(&self, package: &str) -> io::Result<Vec<Advisory>> {
        let h = hash(package);
        let first = self.lines.partition_point(|l| l.0 < h);
        let mut out = Vec::new();
        for (_, at) in self.lines[first..].iter().take_while(|l| l.0 == h) {
            let mut line = Vec::new();
            BufReader::new(At(&self.file, *at)).read_until(b'\n', &mut line)?;
            let text = String::from_utf8_lossy(&line);
            if let Some((name, rest)) = text.split_once('\t')
                && name == package
            {
                out.push(serde_json::from_str(rest)?);
            }
        }
        Ok(out)
    }
}
struct At<'a>(&'a File, u64);
impl Read for At<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read_at(into, self.1)?;
        self.1 += n as u64;
        Ok(n)
    }
}
type Lines = BTreeMap<(String, String), String>;
fn add(all: &mut Lines, some: Vec<Advisory>) -> io::Result<()> {
    for a in some {
        let line = serde_json::to_string(&a)?;
        // Only a name with a tab or a new line in it could be taken for something else.
        if !a.package.contains(['\t', '\n']) {
            all.insert((a.package, a.id), line);
        }
    }
    Ok(())
}
fn write(at: &Path, known: &Known, lines: &Lines) -> io::Result<()> {
    let new = at.with_extension("new");
    let mut w = BufWriter::new(File::create(&new)?);
    writeln!(w, "{}", serde_json::to_string(known)?)?;
    for ((package, _), line) in lines {
        writeln!(w, "{package}\t{line}")?;
    }
    w.into_inner().map_err(io::IntoInnerError::into_error)?.sync_all()?;
    std::fs::rename(new, at)
}
fn read(at: &Path) -> io::Result<Lines> {
    let mut out = Lines::new();
    for line in BufReader::new(File::open(at)?).lines().skip(1) {
        if let Some((_, rest)) = line?.split_once('\t') {
            add(&mut out, vec![serde_json::from_str(rest)?])?;
        }
    }
    Ok(out)
}

#[derive(Default)]
struct Shelf {
    kept: BTreeMap<Ecosystem, Kept>,
    problems: BTreeMap<Ecosystem, String>,
    /// When each is asked for again.
    due: BTreeMap<Ecosystem, u64>,
    stamp: u64,
}
pub struct Advisories {
    from: Place,
    folder: PathBuf,
    out: Reading,
    shelf: RwLock<Shelf>,
    /// Licenses that were asked for since the server started.
    licenses: Mutex<BTreeMap<String, Option<String>>>,
}

impl Advisories {
    /// `folder` is where this server keeps them. It can be deleted while the server is stopped.
    pub fn new(from: Place, folder: PathBuf, out: Reading) -> io::Result<Self> {
        std::fs::create_dir_all(&folder)?;
        let mut shelf = Shelf { stamp: 1, ..Shelf::default() };
        for e in Ecosystem::ALL {
            // One that cannot be read is fetched again when it is needed.
            if let Ok(k) = Kept::open(&file(&folder, e)) {
                shelf.due.insert(e, k.known.at + EVERY);
                shelf.kept.insert(e, k);
            }
        }
        Ok(Advisories { from, folder, out, shelf: RwLock::new(shelf), licenses: Mutex::default() })
    }
    fn shelf(&self) -> std::sync::RwLockReadGuard<'_, Shelf> {
        self.shelf.read().unwrap_or_else(PoisonError::into_inner)
    }
    fn change(&self) -> std::sync::RwLockWriteGuard<'_, Shelf> {
        self.shelf.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// Fetches what is due. Says whether anything was.
    pub fn fetch(&self, now: u64) -> bool {
        let next = self.shelf().due.iter().find(|(_, at)| **at <= now).map(|(e, _)| *e);
        let Some(e) = next else { return false };
        let done = self.fetch_one(e, now);
        let mut s = self.change();
        match done {
            Ok(k) => {
                s.kept.insert(e, k);
                s.problems.remove(&e);
                s.due.insert(e, now + EVERY);
            }
            Err(why) => {
                eprintln!("advisories for {}: {why}", e.name());
                s.problems.insert(e, why);
                s.due.insert(e, now + AGAIN);
            }
        }
        s.stamp += 1;
        true
    }
    fn fetch_one(&self, e: Ecosystem, now: u64) -> Result<Kept, String> {
        let at = file(&self.folder, e);
        let was = self.shelf().kept.get(&e).map(|k| k.known.clone());
        let failed = |e: io::Error| format!("They could not be read: {e}.");
        let (known, lines) = match &self.from {
            Place::Nowhere => return Err("This server does not look for them, because ADVISORIES is off.".into()),
            Place::Folder(f) => {
                let lines = self.in_folder(e, &f.join(e.name())).map_err(failed)?;
                (Known { at: now, newest: String::new() }, lines)
            }
            Place::Address(url) => {
                let base = format!("{url}/{}", e.name());
                let (newest, changed) = self.changed(&base, was.as_ref())?;
                let known = Known { at: now, newest };
                match changed {
                    None => (known, self.all(e, &base)?),
                    Some(ids) => {
                        let mut lines = read(&at).map_err(failed)?;
                        lines.retain(|(_, id), _| !ids.contains(id));
                        for id in ids {
                            // One that was taken away is not there any more.
                            let Some(mut r) = self.out.get(&format!("{base}/{id}.json"))? else { continue };
                            let mut text = Vec::new();
                            r.read_to_end(&mut text).map_err(failed)?;
                            if let Ok(some) = advisory::read(e, &text) {
                                add(&mut lines, some).map_err(failed)?;
                            }
                        }
                        (known, lines)
                    }
                }
            }
        };
        write(&at, &known, &lines).and_then(|()| Kept::open(&at)).map_err(failed)
    }
    /// The time of the latest change, and what changed since. No list if everything is needed.
    fn changed(&self, base: &str, was: Option<&Known>) -> Result<(String, Option<BTreeSet<String>>), String> {
        let url = format!("{base}/modified_id.csv");
        let list = self.out.get(&url)?.ok_or("The list of changes is not there.")?;
        let mut newest = String::new();
        let mut ids = BTreeSet::new();
        for line in BufReader::new(list).lines() {
            let line = line.map_err(|e| format!("The list of changes broke off: {e}."))?;
            let Some((time, id)) = line.split_once(',') else { continue };
            if newest.is_empty() {
                newest = time.to_owned();
            }
            let Some(was) = was.filter(|w| !w.newest.is_empty()) else { return Ok((newest, None)) };
            // To the second, because parts of one are not always written. The latest come first.
            if time.get(..19) < was.newest.get(..19) {
                break;
            }
            // It becomes part of an address.
            if id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
                ids.insert(id.to_owned());
            }
            if ids.len() > MANY {
                return Ok((newest, None));
            }
        }
        Ok((newest, Some(ids)))
    }
    fn all(&self, e: Ecosystem, base: &str) -> Result<Lines, String> {
        let at = file(&self.folder, e).with_extension("zip");
        let mut r = self.out.get(&format!("{base}/all.zip"))?.ok_or("The advisories are not there.")?;
        let read = (|| {
            io::copy(&mut r, &mut File::create(&at)?)?;
            unpack(e, &at)
        })();
        let _ = std::fs::remove_file(&at);
        read.map_err(|e| format!("The advisories broke off: {e}."))
    }
    fn in_folder(&self, e: Ecosystem, folder: &Path) -> io::Result<Lines> {
        let zip = folder.join("all.zip");
        let mut lines = if zip.exists() { unpack(e, &zip)? } else { Lines::new() };
        let all = match std::fs::read_dir(folder) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(lines),
            all => all?,
        };
        for f in all {
            let at = f?.path();
            if at.extension().is_some_and(|x| x == "json") {
                add(&mut lines, advisory::read(e, &std::fs::read(at)?)?)?;
            }
        }
        Ok(lines)
    }

    /// Compares what the organization uses with what is known, if either changed.
    pub fn compare(&self, engine: &Engine, realm: &str, done: &Mutex<Compared>) -> Result<bool, Fault> {
        let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
        parts::check(engine, realm, now(), self, &mut done)
    }

    /// Asks for the licenses of some packages, if any are wanted.
    pub fn ask(&self, engine: &Engine, realm: &str) -> Result<bool, Fault> {
        /// Longer than it takes.
        const HOLD: u64 = 3_600_000;
        // Without a way out, they stay unknown.
        if !matches!(self.from, Place::Address(_)) {
            return Ok(false);
        }
        let Some(e) = engine.take_effect(realm, parts::LICENSES, "server", HOLD, now())? else { return Ok(false) };
        let look = |v: &kernel::View| parts::unlicensed(v, &e.payload);
        let mut out = Licenses::default();
        for key in engine.look(realm, Actor::nobody("system"), now(), look)?.0 {
            // One place that does not answer must not hold up the others.
            if out.failed.contains(&key.0) {
                continue;
            }
            match self.license(key.0, &key.1, &key.2) {
                Ok(license) => out.found.push((key, license)),
                Err(why) => {
                    eprintln!("license of {} {} {}: {why}", key.0.name(), key.1, key.2);
                    out.failed.insert(key.0);
                }
            }
        }
        engine.finish_effect(realm, &e, serde_json::to_value(out)?, now())?;
        Ok(true)
    }
    fn license(&self, e: Ecosystem, name: &str, version: &str) -> Result<Option<String>, String> {
        let id = format!("{} {name} {version}", e.name());
        let known = || self.licenses.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(l) = known().get(&id) {
            return Ok(l.clone());
        }
        let found = self.look_up(e, name, version)?;
        let tidy = found.map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "));
        let found = tidy.filter(|l| !l.is_empty() && l.len() <= 200);
        known().insert(id, found.clone());
        Ok(found)
    }
    fn look_up(&self, e: Ecosystem, name: &str, version: &str) -> Result<Option<String>, String> {
        // Names come from files that anyone can write, and become part of an address.
        let plain = |s: &str| {
            let fits = |b: u8| b.is_ascii_alphanumeric() || b"-_.~+@/:!".contains(&b);
            s.bytes().all(fits) && !s.split(['/', ':']).any(|p| p.is_empty() || p == "." || p == "..")
        };
        if !plain(name) || !plain(version) || version.contains('/') {
            return Ok(None);
        }
        let version = version.replace('+', "%2B");
        let text = |url: String| -> Result<Option<String>, String> {
            let Some(r) = self.out.get(&url)? else { return Ok(None) };
            let mut text = String::new();
            // What is not text says nothing about a license.
            Ok(r.take(20 << 20).read_to_string(&mut text).is_ok().then_some(text))
        };
        let json = |url: String| Ok::<_, String>(text(url)?.and_then(|t| serde_json::from_str::<Value>(&t).ok()));
        let some = |v: &Value| v.as_str().map(str::to_owned);
        Ok(match e {
            Ecosystem::Cargo => {
                // It asks for no more than one request in a second.
                std::thread::sleep(Duration::from_secs(1));
                json(format!("https://crates.io/api/v1/crates/{name}/{version}"))?
                    .and_then(|v| some(&v["version"]["license"]))
            }
            Ecosystem::Npm => {
                let v = json(format!("https://registry.npmjs.org/{}/{version}", name.replacen('/', "%2F", 1)))?;
                v.and_then(|v| some(&v["license"]).or_else(|| some(&v["license"]["type"])))
            }
            Ecosystem::PyPI => json(format!("https://pypi.org/pypi/{name}/{version}/json"))?.and_then(|v| {
                let i = &v["info"];
                // Many give the whole text where the name belongs.
                let short = some(&i["license"]).filter(|l| !l.is_empty() && l.len() < 60 && !l.contains('\n'));
                let classes = i["classifiers"].as_array().into_iter().flatten().filter_map(Value::as_str);
                let classes: Vec<&str> = classes.filter_map(licenses::of_classifier).collect();
                let classes = (!classes.is_empty()).then(|| classes.join(", "));
                some(&i["license_expression"]).or(short).or(classes)
            }),
            Ecosystem::RubyGems => {
                let v = json(format!("https://rubygems.org/api/v2/rubygems/{name}/versions/{version}.json"))?;
                let all =
                    v.map(|v| v["licenses"].as_array().into_iter().flatten().filter_map(some).collect::<Vec<_>>());
                all.map(|a| a.join(", "))
            }
            Ecosystem::Packagist => None,
            Ecosystem::NuGet => {
                let (n, v) = (name.to_lowercase(), version.to_lowercase());
                text(format!("https://api.nuget.org/v3-flatcontainer/{n}/{v}/{n}.nuspec"))?
                    .and_then(|t| nuspec(t.trim_start_matches('\u{feff}')))
            }
            Ecosystem::Maven => {
                let mut at = Some((name.replace(':', "/"), version));
                let mut found = None;
                // One without says that it is as in the one it is based on.
                for _ in 0..4 {
                    let Some((n, v)) = at.take() else { break };
                    let Some((group, artifact)) = n.split_once('/').filter(|n| !n.1.contains('/')) else { break };
                    let group = group.replace('.', "/");
                    let url = format!("https://repo1.maven.org/maven2/{group}/{artifact}/{v}/{artifact}-{v}.pom");
                    let Some(t) = text(url)? else { break };
                    (found, at) = pom(&t);
                    at = at.filter(|(n, v)| plain(n) && plain(v));
                    if found.is_some() {
                        break;
                    }
                }
                found
            }
            Ecosystem::Go => {
                let path: String = name
                    .chars()
                    .flat_map(|c| c.is_uppercase().then_some('!').into_iter().chain(c.to_lowercase()))
                    .collect();
                match self.out.get(&format!("https://proxy.golang.org/{path}/@v/v{version}.zip"))? {
                    None => None,
                    Some(r) => {
                        let mut data = Vec::new();
                        r.take(100 << 20).read_to_end(&mut data).map_err(|e| e.to_string())?;
                        of_module(data)
                    }
                }
            }
        })
    }
}
fn file(folder: &Path, e: Ecosystem) -> PathBuf {
    folder.join(format!("{}.lines", e.name()))
}
fn unpack(e: Ecosystem, at: &Path) -> io::Result<Lines> {
    let mut zip = zip::ZipArchive::new(BufReader::new(File::open(at)?))?;
    let mut lines = Lines::new();
    let mut text = Vec::new();
    for i in 0..zip.len() {
        text.clear();
        zip.by_index(i)?.read_to_end(&mut text)?;
        // One that is not as it should be must not keep the others away.
        if let Ok(some) = advisory::read(e, &text) {
            add(&mut lines, some)?;
        }
    }
    Ok(lines)
}
/// The license in the first folder of a Go module.
fn of_module(data: Vec<u8>) -> Option<String> {
    let mut zip = zip::ZipArchive::new(io::Cursor::new(data)).ok()?;
    let is_one = |n: &str| {
        let name = n.split_once('@').and_then(|(_, r)| r.split_once('/')).map_or("", |r| r.1).to_lowercase();
        !name.contains('/') && ["license", "licence", "copying"].iter().any(|l| name.starts_with(l))
    };
    let all: Vec<String> = zip.file_names().filter(|n| is_one(n)).map(str::to_owned).collect();
    let mut found = BTreeSet::new();
    for n in all {
        let mut text = Vec::new();
        zip.by_name(&n).ok()?.take(1 << 20).read_to_end(&mut text).ok()?;
        found.extend(licenses::of_text(&String::from_utf8_lossy(&text)));
    }
    (!found.is_empty()).then(|| found.into_iter().collect::<Vec<_>>().join(", "))
}
fn child(n: roxmltree::Node, name: &str) -> Option<String> {
    n.children().find(|c| c.tag_name().name() == name).and_then(|c| c.text()).map(|t| t.trim().to_owned())
}
fn nuspec(text: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(text).ok()?;
    let about = doc.root_element().children().find(|c| c.tag_name().name() == "metadata")?;
    let own = about.children().find(|c| c.tag_name().name() == "license" && c.attribute("type") == Some("expression"));
    let own = own.and_then(|l| l.text()).map(|t| t.trim().to_owned());
    own.or_else(|| Some(child(about, "licenseUrl")?.strip_prefix("https://licenses.nuget.org/")?.to_owned()))
}
/// The licenses it names, and the one it is based on, as `group/artifact` and version.
fn pom(text: &str) -> (Option<String>, Option<(String, String)>) {
    let Ok(doc) = roxmltree::Document::parse(text) else { return (None, None) };
    let root = doc.root_element();
    let get = |name: &str| root.children().find(|c| c.tag_name().name() == name);
    let all: Vec<String> =
        get("licenses").into_iter().flat_map(|l| l.children()).filter_map(|l| child(l, "name")).collect();
    let parent = get("parent")
        .and_then(|p| Some((format!("{}/{}", child(p, "groupId")?, child(p, "artifactId")?), child(p, "version")?)));
    ((!all.is_empty()).then(|| all.join(", ")), parent)
}

impl Published for Advisories {
    fn stamp(&self) -> u64 {
        self.shelf().stamp
    }
    fn stands(&self, of: &BTreeSet<Ecosystem>) -> Vec<Stand> {
        let missing = {
            let s = self.shelf();
            of.iter().any(|e| !s.due.contains_key(e))
        };
        if missing {
            let mut s = self.change();
            for e in of {
                s.due.entry(*e).or_insert(0);
            }
        }
        let s = self.shelf();
        let one = |e: &Ecosystem| Stand {
            ecosystem: *e,
            at: s.kept.get(e).map(|k| k.known.at),
            problem: s.problems.get(e).cloned(),
        };
        of.iter().map(one).collect()
    }
    fn about(&self, e: Ecosystem, package: &str) -> Result<Vec<Advisory>, Fault> {
        let s = self.shelf();
        let Some(k) = s.kept.get(&e) else { return Ok(vec![]) };
        k.about(package).map_err(|e| Fault::Broken(format!("the advisories kept here: {e}")))
    }
}

/// What the server does about it, each on a thread of its own.
pub fn start(engine: &Arc<Engine>, all: Arc<Advisories>) {
    std::thread::spawn({
        let all = Arc::clone(&all);
        move || {
            loop {
                if !all.fetch(now()) {
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
        }
    });
    let done = Mutex::new(Compared::default());
    let (e, a) = (Arc::clone(engine), Arc::clone(&all));
    std::thread::spawn(move || crate::upkeep::keep(&e, "advisories", &|realm| a.compare(&e, realm, &done)));
    let e = Arc::clone(engine);
    std::thread::spawn(move || crate::upkeep::keep(&e, "licenses", &|realm| all.ask(&e, realm)));
}
