//! Push. What arrives is kept apart and checked first: that every object is what Git's format
//! says, and that nothing it refers to is missing. It is then packed again with only what the new
//! branches and tags need, so nothing else can come along unseen. The branches move in one
//! operation, `code.push`, as whoever pushes.

use crate::git::{git, said};
use crate::lines::{self, Line};
use crate::{Repository, Result, Trouble};
use code::gate::Move;
use code::model::Pack;
use code::secrets::CredentialAt;
use files::store::Files;
use kernel::{Actor, Fault, Level};
use objects::Oid;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, PipeReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The most one push can bring.
pub const LARGEST: u64 = 20 << 30;
const MOST_MOVES: usize = 1000;

/// A folder that goes away when it is not needed any more.
pub(crate) struct Apart(pub(crate) PathBuf);
impl Drop for Apart {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Mistakes that old programs made and that do no harm. History cannot be changed to fix them.
pub(crate) const FORGIVING: [&str; 8] = [
    "zeroPaddedFilemode",
    "missingSpaceBeforeDate",
    "badTimezone",
    "missingSpaceBeforeEmail",
    "missingEmail",
    "missingNameBeforeEmail",
    "zeroPaddedDate",
    "badDate",
];

struct Asked {
    moves: Vec<Move>,
    sideband: bool,
    detailed: bool,
    atomic: bool,
    options: Vec<String>,
}

impl Repository<'_> {
    /// What a client is told first: where every branch and tag is, and what this server can do.
    pub fn offer_push(&self, over_http: bool, to: &mut dyn Write) -> Result<()> {
        if over_http {
            lines::write(to, b"# service=git-receive-pack\n")?;
            lines::flush(to)?;
        }
        let can = "report-status report-status-v2 delete-refs side-band-64k quiet atomic ofs-delta push-options object-format=sha1 agent=plumbline";
        let none = format!("{} capabilities^{{}}\0{can}\n", "0".repeat(40));
        let mut first = true;
        for r in &self.refs {
            let what = if first { format!("\0{can}") } else { String::new() };
            lines::write(to, format!("{} {}{what}\n", r.target(), r.name()).as_bytes())?;
            first = false;
        }
        if first {
            lines::write(to, none.as_bytes())?;
        }
        lines::flush(to)?;
        to.flush()?;
        Ok(())
    }

    fn asked(from: &mut dyn Read) -> Result<Option<Asked>> {
        let bad = || Trouble::Broken("this is not Git's protocol".into());
        let mut a = Asked { moves: vec![], sideband: false, detailed: false, atomic: false, options: vec![] };
        let mut wants_options = false;
        loop {
            let line = match lines::read_or_end(from)? {
                None if a.moves.is_empty() => return Ok(None),
                None | Some(Line::Other) => return Err(bad()),
                Some(Line::Flush) => break,
                Some(Line::Data(d)) => String::from_utf8(d).map_err(|_| bad())?,
            };
            let (line, can) = line.split_once('\0').unwrap_or((&line, ""));
            for c in can.split_whitespace() {
                match c {
                    "side-band-64k" => a.sideband = true,
                    "report-status" | "report-status-v2" => a.detailed = true,
                    "atomic" => a.atomic = true,
                    "push-options" => wants_options = true,
                    _ => {}
                }
            }
            let line = line.trim_end_matches('\n');
            if line.starts_with("shallow ") {
                // The client has only part of the history. What it leaves out has to be here
                // already, and that is checked like everything else.
                continue;
            }
            let mut parts = line.splitn(3, ' ');
            let mut id = || parts.next().and_then(|p| p.parse::<Oid>().ok()).ok_or_else(bad);
            let (from, to) = (id()?, id()?);
            let name = parts.next().ok_or_else(bad)?.to_owned();
            let there = |id: Oid| (id != Oid([0; 20])).then_some(id);
            a.moves.push(Move { name, from: there(from), to: there(to) });
            if a.moves.len() > MOST_MOVES {
                return Err(Trouble::Fault(Fault::invalid("Push at most 1,000 branches and tags at a time.")));
            }
        }
        if a.moves.is_empty() {
            return Ok(None);
        }
        if wants_options {
            while let Line::Data(d) = lines::read(from)? {
                a.options.push(String::from_utf8_lossy(&d).trim_end().to_owned());
            }
        }
        Ok(Some(a))
    }

    /// Takes one push and answers it. What it refuses, it explains to the client. An error is only
    /// for when there is nobody left to explain it to, or something is broken here.
    pub fn push(&self, one_request: bool, mut from: impl Read + Send + 'static, to: &mut dyn Write) -> Result<()> {
        let Some(asked) = Self::asked(&mut from)? else { return Ok(()) };
        let new = asked.moves.iter().any(|m| m.to.is_some());
        // The rest is read beside everything else. Over a lasting connection it may only end when
        // the client has its answer and hangs up, so nothing here waits for the end.
        let (pack, feed) = io::pipe()?;
        let reading = std::thread::spawn(move || {
            let mut from = from.take(LARGEST);
            let fed = if new { io::copy(&mut from, &mut { feed }) } else { Ok(0) };
            // Once the pack is complete or refused, what else comes is of no use.
            let rest = io::copy(&mut from, &mut io::sink());
            match fed {
                Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(e),
                _ => rest,
            }
        });
        let answer = self.take(&asked, pack);
        // Over HTTP nobody reads an answer before they are done sending.
        if one_request && let Ok(done) = reading.join() {
            done?;
        }
        let mut report = Vec::new();
        let mut notes = String::new();
        let moved = match answer {
            Ok(moves) => {
                lines::write(&mut report, b"unpack ok\n")?;
                moves
            }
            Err(Trouble::Fault(Fault::Refused(r))) => {
                lines::write(&mut report, b"unpack ok\n")?;
                let each = |m: &Move| {
                    // Why this one was refused, where that is known, or what stopped all of them.
                    let own = r.detail["moves"].as_array().into_iter().flatten().find(|x| x["name"] == m.name.as_str());
                    let own = own.and_then(|x| x["refused"]["message"].as_str());
                    let whole = own.is_none() && r.detail["moves"].is_array();
                    let why =
                        if whole { "Not moved, because another one was refused." } else { own.unwrap_or(&r.message) };
                    (m.name.clone(), Some(why.to_owned()))
                };
                asked.moves.iter().map(each).collect()
            }
            Err(e) => {
                eprintln!("push to {}/{}: {e:?}", self.realm, self.repo.id);
                let sorry = match &e {
                    Trouble::Fault(Fault::Store(_)) => "Plumbline cannot reach its storage. Push again in a moment.",
                    _ => "Something is wrong inside Plumbline. Nothing was changed.",
                };
                lines::write(&mut report, format!("unpack {sorry}\n").as_bytes())?;
                asked.moves.iter().map(|m| (m.name.clone(), Some(sorry.to_owned()))).collect()
            }
        };
        for (name, refused) in moved {
            match refused {
                None => {
                    lines::write(&mut report, format!("ok {name}\n").as_bytes())?;
                    let is_new = asked.moves.iter().any(|m| m.name == name && m.from.is_none() && m.to.is_some());
                    let branch = name.strip_prefix("refs/heads/").filter(|b| is_new && *b != self.repo.default_branch);
                    if let (Some(b), Some(at)) = (branch, &self.host.address) {
                        let (org, repo, from) = (&self.realm, escaped(&self.repo.name), escaped(b));
                        let _ = writeln!(
                            notes,
                            "Open a pull request for {b}:\n  {at}/{org}/pulls/new?repo={repo}&branch={from}\n"
                        );
                    }
                }
                Some(why) => {
                    let short = why.split(". ").next().unwrap_or_default().trim_end_matches('.').replace('\n', " ");
                    let short: String = short.chars().take(200).collect();
                    lines::write(&mut report, format!("ng {name} {short}\n").as_bytes())?;
                    if !notes.contains(&why) {
                        let _ = writeln!(notes, "{why}");
                    }
                }
            }
        }
        lines::flush(&mut report)?;
        if asked.sideband {
            for part in notes.as_bytes().chunks(lines::FULL - 1) {
                lines::write(to, &[&[2], part].concat())?;
            }
        }
        if asked.detailed {
            if asked.sideband {
                for part in report.chunks(lines::FULL - 1) {
                    lines::write(to, &[&[1], part].concat())?;
                }
            } else {
                to.write_all(&report)?;
            }
        }
        if asked.sideband {
            lines::flush(to)?;
        }
        to.flush()?;
        Ok(())
    }

    fn take(&self, asked: &Asked, pack: PipeReader) -> Result<Vec<(String, Option<String>)>> {
        let new = asked.moves.iter().any(|m| m.to.is_some());
        let arrived = if new { self.receive(asked, pack)? } else { None };
        let input = json!({
            "repo": self.repo.id,
            "moves": asked.moves,
            "all_or_nothing": asked.atomic,
            "received": arrived.as_ref().map(|a| &a.id),
        });
        let r = self.run("code.push", input)?;
        if let Some(a) = arrived {
            self.hand_over(&a.packed, &a.pack);
        }
        let one = |m: &Value| {
            let text = |v: &Value| v.as_str().map(str::to_owned);
            (text(&m["name"]).unwrap_or_default(), text(&m["refused"]["message"]))
        };
        Ok(r.output["moves"].as_array().into_iter().flatten().map(one).collect())
    }

    /// An empty repository beside this one that sees everything in it.
    pub(crate) fn apart(&self) -> Result<Apart> {
        let n = self.host.next.fetch_add(1, Ordering::Relaxed);
        let apart = Apart(self.host.folder.join("incoming").join(n.to_string()));
        let at = &apart.0;
        fs::create_dir_all(at.join("objects/pack"))?;
        fs::create_dir_all(at.join("objects/info"))?;
        fs::create_dir_all(at.join("refs"))?;
        fs::write(at.join("objects/info/alternates"), format!("{}\n", self.at.join("objects").display()))?;
        fs::copy(self.at.join("packed-refs"), at.join("packed-refs"))?;
        fs::copy(self.at.join("HEAD"), at.join("HEAD"))?;
        fs::copy(self.at.join("config"), at.join("config"))?;
        Ok(apart)
    }

    /// Checks what arrives and puts it in the file store. Gives nothing if everything was here already.
    fn receive(&self, asked: &Asked, pack: PipeReader) -> Result<Option<Arrived>> {
        let apart = self.apart()?;
        let forgiven: Vec<String> = FORGIVING.iter().map(|m| format!("{m}=ignore")).collect();
        let strict = format!("--strict={}", forgiven.join(","));
        let mut c = git(&apart.0);
        c.args(["index-pack", "--stdin", "--fix-thin", &strict, &format!("--max-input-size={LARGEST}")]);
        let o = c.stdin(pack).output()?;
        // It holds the other end of what is read, and has all it needs.
        drop(c);
        if !o.status.success() {
            return Err(refuse(format!(
                "What was pushed is not in order, so nothing was changed. Git says: {}",
                said(&o)
            )));
        }
        let Some(packed) = self.pack(&apart, &asked.moves)? else { return Ok(None) };
        // Credentials are looked for before anything is kept.
        let secrets = look_through(&packed)?;
        let pack = self.store(&packed, code::secrets::LOOKED)?;
        let kept = pack.clone();
        let keep = move |tx: &mut kernel::Tx| Ok(code::ops::push::received(tx, kept, secrets)?.id.into());
        let r = self.host.engine.act(&self.realm, "code.receive", self.actor.clone(), self.now(), keep)?;
        Ok(r.output.as_str().map(|id| Arrived { id: id.to_owned(), pack, packed, _apart: apart }))
    }

    /// Packs only what the new tips need and what is not here. Refuses if anything is missing.
    pub(crate) fn pack(&self, apart: &Apart, moves: &[Move]) -> Result<Option<Packed>> {
        // Walks from each new tip to what is here already, and stops at anything missing.
        let mut tips = String::new();
        for m in moves {
            if let Some(to) = m.to {
                let _ = writeln!(tips, "{to}");
            }
        }
        for r in &self.refs {
            let _ = writeln!(tips, "^{}", r.target());
        }
        let new = apart.0.join("new");
        let mut c = git(&apart.0);
        c.args(["pack-objects", "--revs", "--delta-base-offset", "-q"]).arg(&new);
        let mut child = c.stdin(Stdio::piped()).spawn()?;
        let fed = child.stdin.take().map(|mut i| i.write_all(tips.as_bytes()));
        let o = child.wait_with_output()?;
        if !o.status.success() {
            return Err(refuse(format!(
                "Part of the history is missing, so nothing was changed. If your copy is a shallow one, run git fetch --unshallow first. Git says: {}",
                said(&o)
            )));
        }
        fed.transpose()?;
        let name = String::from_utf8_lossy(&o.stdout).trim().to_owned();
        // Everything that is needed is in the new one. A large repository is not kept here twice.
        fs::remove_dir_all(apart.0.join("objects/pack"))?;
        let mut packed = Packed { path: format!("{}-{name}", new.display()), objects: 0 };
        packed.objects = count(&packed.file("idx"))?;
        Ok((packed.objects > 0).then_some(packed))
    }
    pub(crate) fn store(&self, p: &Packed, looked: u64) -> Result<Pack> {
        let look = |v: &kernel::View| v.require(&self.repo.scope(), Level::Write);
        self.host.engine.look(&self.realm, self.actor.clone(), self.now(), look)?;
        self.keep(p, looked)
    }
    /// All objects of these packs in one.
    pub(crate) fn join(&self, apart: &Apart, packs: &[Pack]) -> Result<Packed> {
        let names: String = packs.iter().map(|p| format!("pack-{}.pack\n", p.hash)).collect();
        let new = apart.0.join("joined");
        let mut c = git(&self.at);
        c.args(["pack-objects", "--stdin-packs", "--delta-base-offset", "-q"]).arg(&new);
        let mut child = c.stdin(Stdio::piped()).spawn()?;
        let fed = child.stdin.take().map(|mut i| i.write_all(names.as_bytes()));
        let o = child.wait_with_output()?;
        if !o.status.success() {
            return Err(Trouble::Broken(format!("putting packs together: {}", said(&o))));
        }
        fed.transpose()?;
        let mut joined =
            Packed { path: format!("{}-{}", new.display(), String::from_utf8_lossy(&o.stdout).trim()), objects: 0 };
        joined.objects = count(&joined.file("idx"))?;
        // Git leaves out what it cannot find, and nothing may be lost here.
        let all = |p: &mut dyn Iterator<Item = objects::Result<Vec<objects::Oid>>>| -> Result<BTreeSet<objects::Oid>> {
            let mut out = BTreeSet::new();
            for ids in p {
                out.extend(ids.map_err(code::packs::fault)?);
            }
            Ok(out)
        };
        let open = |at: PathBuf| -> objects::Result<Vec<objects::Oid>> {
            let read = |end: &str| fs::File::open(at.with_extension(end));
            objects::pack::Pack::open(read("pack")?, read("idx")?)?.all()
        };
        let folder = self.at.join("objects/pack");
        let old = all(&mut packs.iter().map(|p| open(folder.join(format!("pack-{}.pack", p.hash)))))?;
        if old != all(&mut std::iter::once(open(joined.file("pack"))))? {
            return Err(Trouble::Broken("putting packs together: some objects are missing".into()));
        }
        Ok(joined)
    }
    /// Puts a pack in the file store.
    pub(crate) fn keep(&self, p: &Packed, looked: u64) -> Result<Pack> {
        let look = |v: &kernel::View| Ok(v.service::<Files>()?.clone());
        let (files, _) = self.host.engine.look(&self.realm, Actor::nobody("system"), self.now(), look)?;
        let pack = files.put(&mut p.read("pack")?)?;
        let index = files.put(&mut p.read("idx")?)?;
        Ok(Pack {
            repo: self.repo.id.clone(),
            hash: pack.hash,
            index: index.hash,
            size: pack.size,
            objects: p.objects,
            looked,
        })
    }
}
/// The credentials in everything a pack has. With many objects, several threads share the work.
fn look_through(p: &Packed) -> Result<Vec<CredentialAt>> {
    const EACH: usize = 2000;
    let most = code::secrets::LARGEST as u64;
    let pack = objects::pack::Pack::open(p.read("pack")?, p.read("idx")?).map_err(code::packs::fault)?;
    let places = pack.places().map_err(code::packs::fault)?;
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(8);
    let next = AtomicUsize::new(0);
    let parts: Vec<&[u64]> = places.chunks(EACH).collect();
    let look = || {
        let (mut turn, mut found) = (pack.in_turn(), Vec::new());
        while let Some(part) = parts.get(next.fetch_add(1, Ordering::Relaxed)) {
            turn.each(part, most, |o| found.extend(code::secrets::look(o)))?;
        }
        Ok::<_, objects::Damaged>(found)
    };
    let all = std::thread::scope(|s| {
        let work: Vec<_> = (0..threads.min(parts.len())).map(|_| s.spawn(look)).collect();
        work.into_iter().map(std::thread::ScopedJoinHandle::join).collect::<Vec<_>>()
    });
    let mut out = Vec::new();
    for found in all {
        let found = found.map_err(|_| Trouble::Broken("looking for credentials stopped".into()))?;
        out.extend(found.map_err(code::packs::fault)?);
    }
    // The same whichever thread was first.
    out.sort_by(|a, b| (&a.object, a.line, &a.id).cmp(&(&b.object, b.line, &b.id)));
    Ok(out)
}
fn refuse(why: String) -> Trouble {
    Trouble::Fault(Fault::invalid(why))
}

/// What a push brought, in the file store and still here too.
struct Arrived {
    /// What `code.push` knows it by.
    id: String,
    pack: Pack,
    packed: Packed,
    _apart: Apart,
}

/// A pack and its index on disk, checked and with nothing in it that is not needed.
pub(crate) struct Packed {
    path: String,
    objects: u64,
}
impl Packed {
    pub(crate) fn file(&self, end: &str) -> PathBuf {
        PathBuf::from(format!("{}.{end}", self.path))
    }
    fn read(&self, end: &str) -> io::Result<fs::File> {
        fs::File::open(self.file(end))
    }
}

/// How many objects an index lists.
fn count(index: &Path) -> Result<u64> {
    let mut f = fs::File::open(index)?;
    let mut head = [0; 8 + 256 * 4];
    f.read_exact(&mut head)?;
    let last: [u8; 4] = head[head.len() - 4..].try_into().unwrap_or_default();
    Ok(u64::from(u32::from_be_bytes(last)))
}
/// As a value in an address.
fn escaped(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}
