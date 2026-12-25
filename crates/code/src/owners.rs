//! Who owns which code (CODE-9), as said by a file in the repository. A change is judged by the
//! file as it is on the branch it goes to (CODE-17), so give that branch's version here.

use crate::gate::OWNERS;
use crate::packs::fault;
use kernel::access::Place;
use kernel::*;
use objects::{Mode, Oid, Source, paths, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One line that says who owns some paths.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Owned {
    pub line: u32,
    pub pattern: String,
    /// Nobody, if empty: these paths need no owner's review.
    pub owners: Vec<Subject>,
}
/// Something in a settings file that has no effect as it is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Problem {
    pub line: u32,
    pub text: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Owners {
    /// The file this comes from. Absent if the repository has none.
    pub file: Option<String>,
    pub lines: Vec<Owned>,
    pub problems: Vec<Problem>,
}
impl Owners {
    /// Who owns a file. The last line that covers it decides, as in other products.
    pub fn of(&self, file: &str) -> &[Subject] {
        self.line_for(file).map_or(&[], |l| &l.owners)
    }
    pub fn line_for(&self, file: &str) -> Option<&Owned> {
        self.lines.iter().rev().find(|l| paths::covers(&l.pattern, file))
    }
    /// The files each owner is responsible for, out of these.
    pub fn split<'a>(&self, files: impl IntoIterator<Item = &'a str>) -> BTreeMap<Subject, BTreeSet<String>> {
        let mut out: BTreeMap<Subject, BTreeSet<String>> = BTreeMap::new();
        for f in files {
            for o in self.of(f) {
                out.entry(o.clone()).or_default().insert(f.to_owned());
            }
        }
        out
    }
}

/// The owners of the files in a tree.
pub fn read(v: &View, s: &impl Source, tree: Oid) -> Result<Owners, Fault> {
    for file in OWNERS {
        let Some(e) = walk::at_path(s, tree, file).map_err(fault)? else { continue };
        if !matches!(e.mode, Mode::File | Mode::Executable) {
            continue;
        }
        let text = String::from_utf8_lossy(&s.blob(e.id).map_err(fault)?).into_owned();
        return parse(v, file, &text);
    }
    Ok(Owners::default())
}

/// The lines of a settings file that say something, with their numbers from 1.
pub(crate) fn lines(text: &str) -> impl Iterator<Item = (u32, &str)> {
    let numbered = (1..).zip(text.lines());
    numbered.map(|(n, l)| (n, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
}

fn parse(v: &View, file: &str, text: &str) -> Result<Owners, Fault> {
    let mut out = Owners { file: Some(file.into()), ..Owners::default() };
    // The same few names come up again and again.
    let mut known: BTreeMap<String, Result<Subject, String>> = BTreeMap::new();
    for (line, l) in lines(text) {
        let l = l.split_once(" #").map_or(l, |(l, _)| l);
        let mut words = l.split_whitespace();
        let Some(pattern) = words.next() else { continue };
        if let Some(p) = paths::problem(pattern) {
            out.problems.push(Problem { line, text: p.into() });
            continue;
        }
        let mut owners = Vec::new();
        for w in words {
            let found = match known.get(w) {
                Some(f) => f.clone(),
                None => {
                    let f = who(v, w)?;
                    known.insert(w.into(), f.clone());
                    f
                }
            };
            match found {
                Ok(s) if owners.contains(&s) => {}
                Ok(s) => owners.push(s),
                Err(text) => out.problems.push(Problem { line, text }),
            }
        }
        out.lines.push(Owned { line, pattern: pattern.into(), owners });
    }
    Ok(out)
}

/// Whom a name in such a file stands for: `@ana` or `@payments`, or `@acme/payments` as other
/// products write teams.
fn who(v: &View, word: &str) -> Result<Result<Subject, String>, Fault> {
    let Some(name) = word.strip_prefix('@') else {
        let say = format!("{word} is not a name. Write people, agents and teams as @name.");
        return Ok(Err(say));
    };
    let (team_only, name) = name.rsplit_once('/').map_or((false, name), |(_, n)| (true, n));
    let name = name.to_lowercase();
    // Who owns code is for everyone to see who can read the code.
    v.as_system("names in a file that the reader can read", |v| {
        let team = v.get::<Place>(&Scope::team(&name).0)?.map(|_| Subject::Team(name.clone()));
        if team_only {
            return Ok(team.ok_or_else(|| format!("There is no team called {name}.")));
        }
        let mut members = v.by::<Member>("handle", &(&name,), None, 100)?.items;
        members.retain(|m| m.active);
        Ok(match (team, members.as_slice()) {
            (Some(t), []) => Ok(t),
            (None, [m]) => Ok(Subject::Member(m.id.clone())),
            (None, []) => Err(format!("Nobody here is called @{name}. Name a member or a team.")),
            (Some(_), _) => Err(format!("@{name} is both a team and a member. Write @team/{name} for the team.")),
            (None, _) => {
                Err(format!("Several members are called @{name}. Name a team instead, or give them different names."))
            }
        })
    })
}
