//! Mirrors: fetching from another Git host and pushing to one (CODE-15).
//!
//! `git` speaks to an address on this machine that leads to the other host and nowhere else. So
//! where it may go, and what it signs in with, stays with the server.

use crate::git::{git, said};
use crate::receive::FORGIVING;
use crate::{Repository, Result, Trouble};
use code::gate::Move;
use code::model::{HEADS, Pack, TAGS};
use objects::Oid;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Output, Stdio};

/// How many branches are pushed at once. More would not fit on a command line.
const TOGETHER: usize = 200;

/// The branches and tags another host has.
#[derive(Debug, Default)]
pub struct Theirs {
    /// The first is the default branch, if it has one.
    pub default: Option<String>,
    pub refs: BTreeMap<String, Oid>,
}
/// What a push to another host did.
#[derive(Debug, Default)]
pub struct Sent {
    /// Where each branch and tag is there now, as far as it is ours.
    pub known: BTreeMap<String, Oid>,
    /// Those that were not taken, with what was said.
    pub refused: Vec<(String, String)>,
}

impl Repository<'_> {
    fn ask(&self, url: &str, args: &[&str]) -> Result<Output> {
        let mut c = git(&self.at);
        c.args(["-c", "http.followRedirects=false", "-c", "credential.helper="]);
        Ok(c.args(args).arg(url).output()?)
    }

    pub fn look_there(&self, url: &str) -> Result<Theirs> {
        let o = self.ask(url, &["ls-remote", "--symref"])?;
        if !o.status.success() {
            return Err(Trouble::Broken(said(&o)));
        }
        let mut found = Theirs::default();
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            let Some((what, name)) = line.split_once('\t') else { continue };
            if name == "HEAD" {
                found.default = found.default.or_else(|| what.strip_prefix("ref: ").map(str::to_owned));
            } else if let Ok(id) = what.parse::<Oid>()
                && (name.starts_with(HEADS) || name.starts_with(TAGS) && !name.ends_with("^{}"))
            {
                found.refs.insert(name.to_owned(), id);
            }
        }
        Ok(found)
    }

    /// Brings what these moves need, checked like a push, and puts it in the file store. Nothing if
    /// all of it is here already.
    pub fn bring_from(&self, url: &str, moves: &[Move]) -> Result<Option<Pack>> {
        let apart = self.apart()?;
        let at = &apart.0;
        let mut wanted = String::new();
        for m in moves.iter().filter(|m| m.to.is_some()) {
            let _ = writeln!(wanted, "+{0}:refs/new/{0}", m.name);
        }
        if wanted.is_empty() {
            return Ok(None);
        }
        let mut c = git(at);
        c.args(["-c", "http.followRedirects=false", "-c", "credential.helper=", "-c", "fetch.fsckObjects=true"]);
        for mistake in FORGIVING {
            c.args(["-c", &format!("fetch.fsck.{mistake}=ignore")]);
        }
        c.args(["fetch", "-q", "--no-tags", "--no-write-fetch-head", "--no-recurse-submodules", "--stdin", url]);
        let mut child = c.stdin(Stdio::piped()).spawn()?;
        let fed = child.stdin.take().map(|mut i| i.write_all(wanted.as_bytes()));
        let o = child.wait_with_output()?;
        if !o.status.success() {
            return Err(Trouble::Broken(said(&o)));
        }
        fed.transpose()?;
        let packed = self.pack(&apart, moves)?;
        // What decides here is what the other host says, so a credential in it is reported and not
        // refused: it is looked for in the background, as in any history that came before.
        packed.map(|p| self.store(&p, 0)).transpose()
    }

    /// Makes branches and tags there what they are here. `known` is where they were there the last
    /// time. One that is somewhere else since then is left alone.
    pub fn send_to(&self, url: &str, ours: &BTreeMap<String, Oid>, known: &BTreeMap<String, Oid>) -> Result<Sent> {
        let theirs = self.look_there(url)?;
        let mut sent = Sent { known: known.clone(), refused: Vec::new() };
        sent.known.retain(|name, _| ours.contains_key(name) || theirs.refs.contains_key(name));
        let mut specs = Vec::new();
        for (name, id) in ours {
            match theirs.refs.get(name) {
                Some(there) if there == id => {
                    sent.known.insert(name.clone(), *id);
                }
                // Theirs is only replaced if it is what we put there.
                there => {
                    let ours = known.get(name).filter(|k| Some(*k) == there);
                    let lease = ours.map(|k| format!("--force-with-lease={name}:{k}"));
                    specs.push((name.clone(), Some(*id), lease, format!("{id}:{name}")));
                }
            }
        }
        for (name, id) in known.iter().filter(|(name, _)| !ours.contains_key(*name)) {
            if theirs.refs.contains_key(name) {
                let lease = Some(format!("--force-with-lease={name}:{id}"));
                specs.push((name.clone(), None, lease, format!(":{name}")));
            }
        }
        for some in specs.chunks(TOGETHER) {
            let mut c = git(&self.at);
            c.args(["-c", "http.followRedirects=false", "-c", "credential.helper=", "push", "--porcelain"]);
            c.args(some.iter().filter_map(|s| s.2.as_ref())).arg(url).args(some.iter().map(|s| &s.3));
            let o = c.output()?;
            let text = String::from_utf8_lossy(&o.stdout).into_owned();
            let mut heard = false;
            for line in text.lines() {
                let mut parts = line.splitn(3, '\t');
                let (Some(flag), Some(spec), Some(says)) = (parts.next(), parts.next(), parts.next()) else { continue };
                let name = spec.rsplit_once(':').map_or(spec, |(_, n)| n);
                let Some((name, to, ..)) = some.iter().find(|s| s.0 == name) else { continue };
                heard = true;
                if flag == "!" {
                    sent.refused.push((name.clone(), says.to_owned()));
                    continue;
                }
                match to {
                    Some(id) => sent.known.insert(name.clone(), *id),
                    None => sent.known.remove(name),
                };
            }
            if !heard {
                return Err(Trouble::Broken(said(&o)));
            }
        }
        Ok(sent)
    }
}
