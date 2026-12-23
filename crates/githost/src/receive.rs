//! Push. What arrives is kept apart and checked first: that every object is what Git's format
//! says, and that nothing it refers to is missing. It is then packed again with only what the new
//! branches and tags need, so nothing else can come along unseen. The branches move in one
//! operation, `code.push`, as whoever pushes.

use crate::git::{git, said};
use crate::lines::{self, Line};
use crate::{Repository, Result, Trouble};
use code::gate::Move;
use code::model::Pack;
use files::store::Files;
use kernel::{Fault, Level};
use objects::Oid;
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering;

/// The most one push can bring.
pub const LARGEST: u64 = 20 << 30;
const MOST_MOVES: usize = 1000;

/// A folder that goes away when it is not needed any more.
struct Apart(PathBuf);
impl Drop for Apart {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Mistakes that old programs made and that do no harm. History cannot be changed to fix them.
const FORGIVEN: &str = "--strict=zeroPaddedFilemode=ignore,missingSpaceBeforeDate=ignore,badTimezone=ignore,missingSpaceBeforeEmail=ignore,missingEmail=ignore,missingNameBeforeEmail=ignore,zeroPaddedDate=ignore,badDate=ignore";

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
    pub fn push(&self, from: &mut dyn Read, to: &mut dyn Write) -> Result<()> {
        let Some(asked) = Self::asked(from)? else { return Ok(()) };
        let answer = self.take(&asked, from);
        // Nobody reads an answer before they are done sending.
        io::copy(&mut from.take(LARGEST), &mut io::sink())?;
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
                None => lines::write(&mut report, format!("ok {name}\n").as_bytes())?,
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

    fn take(&self, asked: &Asked, from: &mut dyn Read) -> Result<Vec<(String, Option<String>)>> {
        let received = if asked.moves.iter().any(|m| m.to.is_some()) { self.receive(asked, from)? } else { None };
        let input = json!({
            "repo": self.repo.id,
            "moves": asked.moves,
            "all_or_nothing": asked.atomic,
            "received": received,
        });
        let r = self.run("code.push", input)?;
        let one = |m: &Value| {
            let text = |v: &Value| v.as_str().map(str::to_owned);
            (text(&m["name"]).unwrap_or_default(), text(&m["refused"]["message"]))
        };
        Ok(r.output["moves"].as_array().into_iter().flatten().map(one).collect())
    }

    /// Checks what arrives and puts it in the file store. Gives the identifier to finish with, or
    /// nothing if everything was here already.
    fn receive(&self, asked: &Asked, from: &mut dyn Read) -> Result<Option<String>> {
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

        let refuse = |why: String| Trouble::Fault(Fault::invalid(why));
        let mut c = git(at);
        c.args(["index-pack", "--stdin", "--fix-thin", FORGIVEN, &format!("--max-input-size={LARGEST}")]);
        let mut child = c.stdin(Stdio::piped()).spawn()?;
        let fed = child.stdin.take().map(|mut i| io::copy(from, &mut i));
        let o = child.wait_with_output()?;
        if !o.status.success() {
            return Err(refuse(format!(
                "What was pushed is not in order, so nothing was changed. Git says: {}",
                said(&o)
            )));
        }
        if let Some(Err(e)) = fed.filter(|f| f.as_ref().is_err_and(|e| e.kind() != io::ErrorKind::BrokenPipe)) {
            return Err(e.into());
        }

        // Walks from each new tip to what is here already, and stops at anything missing.
        let mut tips = String::new();
        for m in &asked.moves {
            if let Some(to) = m.to {
                let _ = writeln!(tips, "{to}");
            }
        }
        for r in &self.refs {
            let _ = writeln!(tips, "^{}", r.target());
        }
        let new = at.join("new");
        let mut c = git(at);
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
        let file = |end: &str| PathBuf::from(format!("{}-{name}.{end}", new.display()));
        let objects = count(&file("idx"))?;
        if objects == 0 {
            return Ok(None);
        }

        let realm = &self.realm;
        let look = |v: &kernel::View| {
            v.require(&self.repo.scope(), Level::Write)?;
            Ok(v.service::<Files>()?.clone())
        };
        let (files, _) = self.host.engine.look(realm, self.actor.clone(), self.now(), look)?;
        let pack = files.put(&mut fs::File::open(file("pack"))?)?;
        let index = files.put(&mut fs::File::open(file("idx"))?)?;
        let pack = Pack { repo: self.repo.id.clone(), hash: pack.hash, index: index.hash, size: pack.size, objects };
        let keep = move |tx: &mut kernel::Tx| Ok(code::ops::push::received(tx, pack)?.id.into());
        let r = self.host.engine.act(realm, "code.receive", self.actor.clone(), self.now(), keep)?;
        Ok(r.output.as_str().map(str::to_owned))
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
