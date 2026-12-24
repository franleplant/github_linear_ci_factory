//! The map of a repository (CODE-19): its parts in plain words, and what is known about each.

use super::{find, to_change};
use crate::brought;
use crate::map::{self, Around, Asking, Changed, Described, Holds, How, Look, MapOf, Part, Touch, Use, Words};
use crate::model::{PartDescribed, Repo};
use crate::packs::fault;
use kernel::*;
use objects::{Oid, Source, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const MONTH: u64 = 30 * 24 * 60 * 60 * 1000;

/// Who wrote what is said about a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WrittenBy {
    /// It is in the code of the part itself.
    Code,
    /// A person wrote it for the map.
    Person,
    /// A model, or another program, wrote it. It can be wrong, and people can correct it.
    Program,
}
/// What a part does, in plain words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Does {
    pub text: String,
    pub written_by: WrittenBy,
    /// Who wrote it for the map, and when. Absent for what the code itself says.
    pub by: Option<Author>,
    pub at: Option<u64>,
    pub model: Option<String>,
    /// The version of the code it describes. For the words of the code, that of the map.
    pub commit: Oid,
    /// The file and line that says it, or the folder that it describes.
    pub path: String,
    pub line: Option<u32>,
    /// The code changed since it was written, so it may no longer be right.
    pub out_of_date: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Claims {
    pub supported: usize,
    pub failing: usize,
    /// Nothing speaks for them or against them yet.
    pub open: usize,
}
impl Claims {
    fn of<'a>(all: impl Iterator<Item = &'a Holds>) -> Self {
        let mut c = Claims::default();
        for h in all {
            match h.good {
                Some(true) => c.supported += 1,
                Some(false) => c.failing += 1,
                None => c.open += 1,
            }
        }
        c
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PartView {
    /// Its folder. Empty for everything that is in no other part.
    pub path: String,
    /// The package it is, if it is one.
    pub package: Option<String>,
    pub files: usize,
    /// Absent while nobody said, and its code does not either.
    pub does: Option<Does>,
    /// The parts it depends on, by their folders.
    pub uses: Vec<String>,
    /// The parts that depend on it.
    pub used_by: Vec<String>,
    /// What should always hold for it.
    pub claims: Claims,
    /// How many changes it had in the last 30 days, and when the last one was.
    pub changes: usize,
    pub changed_at: Option<u64>,
    /// The last time that a person read, reviewed or approved something in it.
    pub looked: Option<Look>,
    /// It changes often, and no person looked at it for a week or longer: how many changes nobody
    /// has seen.
    pub unseen: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MapIn {
    pub repo: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MapOut {
    /// The version of the default branch it is from. Absent until the first one was read.
    pub commit: Option<Oid>,
    /// The code changed, and this is from before.
    pub reading: bool,
    /// Those that people should look at first, then by folder.
    pub parts: Vec<PartView>,
    /// What should always hold for the whole repository, and not for one part.
    pub whole: Claims,
    /// A model can describe parts, because the organization has connected one.
    pub has_model: bool,
    /// How many parts a model is describing now.
    pub writing: usize,
    /// Why a model could not describe some of them when it was last asked.
    pub problem: Option<String>,
}

/// All that is known about a repository, read once.
struct Known {
    repo: Repo,
    map: MapOf,
    holds: Vec<Holds>,
    touched: Vec<Touch>,
    looks: BTreeMap<String, BTreeMap<How, Look>>,
    described: BTreeMap<String, Described>,
}
fn known(v: &View, repo: Repo) -> Result<Result<Known, Repo>, Fault> {
    let Some(map) = v.get::<MapOf>(&repo.id)? else { return Ok(Err(repo)) };
    let holds = (v.service::<Around>()?.holds)(v, &repo)?;
    let touched = v.list::<Touch>(&(&repo.id,), None, usize::MAX)?.items;
    let looks = map::looks(v, &repo.id, &map.parts)?;
    let described = v.list::<Described>(&(&repo.id,), None, usize::MAX)?.items;
    let described = described.into_iter().map(|d| (d.part.clone(), d)).collect();
    Ok(Ok(Known { repo, map, holds, touched, looks, described }))
}
impl Known {
    fn does(&self, p: &Part) -> Option<Does> {
        if let Some(d) = self.described.get(&p.path) {
            return Some(Does {
                text: d.text.clone(),
                written_by: if d.by_person { WrittenBy::Person } else { WrittenBy::Program },
                by: Some(d.by.clone()),
                at: Some(d.at),
                model: d.model.clone(),
                commit: d.commit,
                path: d.part.clone(),
                line: None,
                out_of_date: d.print != p.print,
            });
        }
        p.words.as_ref().map(|w: &Words| Does {
            text: w.text.clone(),
            written_by: WrittenBy::Code,
            by: None,
            at: None,
            model: None,
            commit: self.map.commit,
            path: w.path.clone(),
            line: Some(w.line),
            out_of_date: false,
        })
    }
    fn holds(&self, part: &str) -> impl Iterator<Item = &Holds> {
        let ours = move |h: &&Holds| map::is_about(&h.paths, &self.map.parts, part);
        self.holds.iter().filter(ours)
    }
    fn touched(&self, part: &str) -> impl Iterator<Item = &Touch> {
        self.touched.iter().filter(move |t| t.parts.iter().any(|p| p == part))
    }
    fn view(&self, p: &Part, now: u64) -> PartView {
        let last = self.looks.get(&p.path).and_then(|l| l.values().max_by_key(|l| (l.at, l.how))).cloned();
        let begun = self.touched(&p.path).last().map_or(now, |t| t.at);
        let used_by = self.map.parts.iter().filter(|q| q.uses.iter().any(|u| u.part == p.path));
        PartView {
            path: p.path.clone(),
            package: p.package.clone(),
            files: p.files,
            does: self.does(p),
            uses: p.uses.iter().map(|u| u.part.clone()).collect(),
            used_by: used_by.map(|q| q.path.clone()).collect(),
            claims: Claims::of(self.holds(&p.path)),
            changes: self.touched(&p.path).filter(|t| t.at + MONTH > now).count(),
            changed_at: self.touched(&p.path).next().map(|t| t.at),
            unseen: map::unseen(self.touched(&p.path).map(|t| t.at), last.as_ref().map(|l| l.at), begun, now),
            looked: last,
        }
    }
}

operation!(Map: MapIn => MapOut, "code.map", "Map", "The parts of a repository in plain words: what each does, which others it uses, what should always hold for it, how often it changes, and when a person last looked. Read it before working in a repository you do not know.");
impl Query for Map {
    fn run(v: &View, i: MapIn) -> Result<MapOut, Fault> {
        let repo = find(v, &i.repo)?;
        let reading = map::is_waiting(v, &repo.id)?;
        let has_model = (v.service::<Around>()?.can_write)(v)?;
        let Ok(k) = known(v, repo)? else {
            let whole = Claims::default();
            return Ok(MapOut { commit: None, reading, parts: vec![], whole, has_model, writing: 0, problem: None });
        };
        let asked = v.list::<Asking>(&(&k.repo.id,), None, usize::MAX)?.items;
        let writing = asked.iter().filter(|a| a.problem.is_none()).count();
        let problem = asked.into_iter().max_by_key(|a| a.at).and_then(|a| a.problem);
        let mut parts: Vec<PartView> = k.map.parts.iter().map(|p| k.view(p, v.now())).collect();
        parts.retain(|p| p.files > 0);
        parts.sort_by_key(|p| (std::cmp::Reverse(p.unseen), p.path.is_empty(), p.path.clone()));
        let everywhere = |h: &&Holds| {
            !k.map.parts.iter().any(|p| !p.path.is_empty() && map::is_about(&h.paths, &k.map.parts, &p.path))
        };
        let whole = Claims::of(k.holds.iter().filter(everywhere));
        Ok(MapOut { commit: Some(k.map.commit), reading, whole, parts, has_model, writing, problem })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichPart {
    pub repo: String,
    /// Its folder, as `code.map` gives it. For a file or folder in it, you get the part it is in.
    /// Empty for everything that is in no other part.
    pub part: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UsedBy {
    /// The folder of the part that uses it.
    pub part: String,
    pub files: usize,
    /// One place that shows it.
    pub path: String,
    pub line: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PartDetail {
    #[serde(flatten)]
    pub part: PartView,
    pub commit: Oid,
    /// The code changed, and this is from before.
    pub reading: bool,
    /// Each use, with one place that shows it.
    pub uses_at: Vec<Use>,
    pub used_at: Vec<UsedBy>,
    pub holds: Vec<Holds>,
    /// The latest changes of the last 90 days, at most 20, with what brought each.
    pub latest: Vec<Changed>,
    /// The last time that a person read, reviewed and approved something in it.
    pub looks: Vec<Look>,
}
fn part(v: &View, k: &Known, at: &str) -> Result<PartDetail, Fault> {
    let at = at.trim_matches('/');
    let there = k.map.parts.iter().map(|p| p.path.as_str());
    let path = outline::layout::part_of(there, at);
    let s = k.repo.reader(v)?;
    let p = k.map.parts.iter().find(|p| p.path == path).ok_or_else(|| Fault::not_found("such part"))?;
    if path != at {
        // Something that is not there is in no part.
        let tree = s.commit(k.map.commit).map_err(fault)?.tree;
        walk::at_path(&s, tree, at).map_err(fault)?.ok_or_else(|| Fault::not_found("such part"))?;
    }
    let latest: Vec<&Touch> = k.touched(path).take(20).collect();
    let mut by = brought::of(v, &k.repo, &latest.iter().map(|t| t.commit).collect::<Vec<_>>())?;
    let mut changed = Vec::new();
    for t in latest {
        changed.push(Changed {
            commit: t.commit,
            title: s.commit(t.commit).map_err(fault)?.title().to_owned(),
            at: t.at,
            brought: by.remove(&t.commit.to_string()),
        });
    }
    let used = k.map.parts.iter().flat_map(|q| q.uses.iter().filter(|u| u.part == path).map(move |u| (q, u)));
    Ok(PartDetail {
        part: k.view(p, v.now()),
        commit: k.map.commit,
        reading: map::is_waiting(v, &k.repo.id)?,
        uses_at: p.uses.clone(),
        used_at: used
            .map(|(q, u)| UsedBy { part: q.path.clone(), files: u.files, path: u.path.clone(), line: u.line })
            .collect(),
        holds: k.holds(path).cloned().collect(),
        latest: changed,
        looks: k.looks.get(path).into_iter().flat_map(BTreeMap::values).cloned().collect(),
    })
}
fn not_yet(r: Repo) -> Fault {
    Fault::conflict(format!("The code of {} is still being read. Try again in a moment.", r.name))
}
operation!(GetPart: WhichPart => PartDetail, "code.part", "Part of the map", "One part of a repository: what it does, the places that show what it uses and what uses it, what should always hold for it, its latest changes, and who last reviewed or approved something there.");
impl Query for GetPart {
    fn run(v: &View, i: WhichPart) -> Result<PartDetail, Fault> {
        let k = known(v, find(v, &i.repo)?)?.map_err(not_yet)?;
        part(v, &k, &i.part)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DescribeIn {
    pub repo: String,
    /// Its folder, as `code.map` gives it. Empty for everything that is in no other part.
    pub part: String,
    /// What it does, in a few plain sentences. Leave it empty to go back to what the code says.
    pub text: String,
}
operation!(Describe: DescribeIn => PartDetail, "code.describe_part", "Describe a part", "Says in plain words what a part of a repository does. What a person wrote is only changed by a person. What a program wrote is marked as such, and either is marked as out of date once the code changes.");
impl Command for Describe {
    fn run(tx: &mut Tx, i: DescribeIn) -> Result<PartDetail, Fault> {
        let repo = to_change(tx, &i.repo, Level::Write)?;
        let k = known(tx, repo)?.map_err(not_yet)?;
        let text = i.text.trim();
        let Some(p) = k.map.parts.iter().find(|p| p.path == i.part.trim_matches('/')) else {
            return Err(Fault::not_found("such part. Give its folder as code.map shows it"));
        };
        if text.chars().count() > map::LONGEST {
            return Err(Fault::invalid(format!(
                "Say it in at most {} characters. The rest belongs in the code.",
                map::LONGEST
            )));
        }
        let old = k.described.get(&p.path);
        let by_person = tx.actor().is_on_screen();
        if old.is_some_and(|o| o.by_person) && !by_person {
            return Err(Fault::conflict(
                "A person wrote this, so only a person changes it. If it is wrong, tell them what to correct.",
            ));
        }
        match old {
            Some(o) if text.is_empty() => tx.remove(o)?,
            _ if text.is_empty() => {}
            _ => {
                let origin = tx.origin(&k.repo.scope(), &[text], None)?;
                tx.put(&Described {
                    repo: k.repo.id.clone(),
                    part: p.path.clone(),
                    text: text.into(),
                    origin,
                    by: tx.actor().author(),
                    by_person,
                    model: None,
                    at: tx.now(),
                    commit: k.map.commit,
                    print: p.print.clone(),
                })?;
            }
        }
        let e = PartDescribed { repo: k.repo.id.clone(), by_person };
        tx.emit(&k.repo.scope(), &k.repo.subject(), &e)?;
        let k = known(tx, k.repo)?.map_err(not_yet)?;
        part(tx, &k, &i.part)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskIn {
    pub repo: String,
    /// The folders of the parts to describe, as `code.map` gives them. If left out, those that
    /// nobody has described and whose code does not say, and those where what a model wrote is out
    /// of date.
    #[serde(default)]
    pub parts: Option<Vec<String>>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskOut {
    /// The parts that a model describes now. The map shows each as soon as it is there.
    pub parts: Vec<String>,
}
operation!(AskWords: AskIn => AskOut, "code.write_descriptions", "Have a model describe parts", "Has the organization's model say what parts of a repository do, from their code. The organization pays for it. What it writes is marked, and replaces nothing that a person wrote. If you know the code, use code.describe_part and say it yourself.");
impl Command for AskWords {
    fn run(tx: &mut Tx, i: AskIn) -> Result<AskOut, Fault> {
        const MOST: usize = 100;
        let repo = to_change(tx, &i.repo, Level::Write)?;
        if !(tx.service::<Around>()?.can_write)(tx)? {
            return Err(Fault::conflict(
                "Nobody has connected a model yet, and this needs one. Whoever manages agents can connect it. You can also describe a part yourself.",
            ));
        }
        let k = known(tx, repo)?.map_err(not_yet)?;
        let by_person = |p: &str| k.described.get(p).is_some_and(|d| d.by_person);
        let parts: Vec<String> = match i.parts {
            Some(asked) => {
                let mut out = Vec::new();
                for a in asked {
                    let a = a.trim_matches('/').to_owned();
                    if !k.map.parts.iter().any(|p| p.path == a) {
                        return Err(Fault::not_found("such part. Give folders as code.map shows them"));
                    }
                    if by_person(&a) {
                        return Err(Fault::conflict(format!(
                            "A person described {a}, and a model does not replace that. Leave it out."
                        )));
                    }
                    if !out.contains(&a) {
                        out.push(a);
                    }
                }
                out
            }
            None => {
                let wanted = |p: &&Part| k.does(p).is_none_or(|d| d.model.is_some() && d.out_of_date) && p.files > 0;
                k.map.parts.iter().filter(wanted).map(|p| p.path.clone()).collect()
            }
        };
        if parts.len() > MOST {
            return Err(Fault::invalid(format!("At most {MOST} parts can be described at once. Name some of them.")));
        }
        for p in &parts {
            let known = tx.get::<Asking>(&(k.repo.id.clone(), p.clone()))?;
            if known.is_none_or(|a| a.problem.is_some()) {
                map::ask(tx, &k.repo, p)?;
            }
        }
        Ok(AskOut { parts })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadIn {
    pub repo: String,
    /// The file that was read.
    pub path: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Noted {
    /// Whether it was noted: only what a person reads on screen is, because the map says when
    /// people looked.
    pub by_person: bool,
}
operation!(NoteRead: ReadIn => Noted, "code.note_read", "Note that you read a file", "Tells the map of a repository that a person read something there. Plumbline does this by itself while you have a file open. It keeps when, and never who. What a program reads is not noted.");
impl Command for NoteRead {
    fn run(tx: &mut Tx, i: ReadIn) -> Result<Noted, Fault> {
        let repo = find(tx, &i.repo)?;
        let by_person = tx.actor().is_on_screen();
        map::looked(tx, &repo.id, [i.path.trim_matches('/')], How::Read, None)?;
        Ok(Noted { by_person })
    }
}
