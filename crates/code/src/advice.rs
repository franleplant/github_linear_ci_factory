//! What a repository published about a vulnerability of its own (CODE-20). It reaches the
//! repositories that use the package in the same way as everything else that is published
//! (CODE-14), see [`crate::parts`].

use crate::parts::{MadeOf, ToCheck};
use kernel::record::index;
use kernel::*;
use packages::Ecosystem;
use packages::advisory::{Range, Severity};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// An advisory. Everyone who can read the repository can read it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RepositoryAdvisory")]
pub struct Advice {
    pub id: String,
    /// The repository it is about, by identifier.
    pub repo: String,
    #[serde(flatten)]
    pub text: AdviceText,
    /// Whoever published it, or agreed that it is published once the fix merges.
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    /// When it was last corrected, if it was.
    pub changed_at: Option<u64>,
    /// Who found the vulnerability, if they want to be named.
    pub credit: Option<String>,
    /// The commits that fix it.
    pub commits: Vec<String>,
    pub withdrawn: Option<Withdrawn>,
}
/// What an advisory says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AdvisoryText")]
pub struct AdviceText {
    pub title: String,
    /// Markdown: what someone could do with it, and what to do until the fixed version is in use.
    pub details: String,
    pub severity: Severity,
    pub affected: Vec<Affected>,
    pub origin: Origin,
}
/// The versions with the vulnerability.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AdvisoryAffected")]
pub struct Affected {
    /// Where others get it from. Repositories that use the package are told. Left out, it is about
    /// something that is no package, and nobody can be told.
    #[serde(default)]
    pub ecosystem: Option<Ecosystem>,
    /// The name of the package, or of what it is about.
    pub name: String,
    /// The first version with the vulnerability. Every version before the fixed one if left out.
    #[serde(default)]
    pub from: Option<String>,
    /// The first version without it.
    pub fixed: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AdvisoryWithdrawn")]
pub struct Withdrawn {
    pub by: Author,
    pub at: u64,
    pub reason: String,
}
impl Record for Advice {
    const TABLE: &'static str = "code_advice";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("repo", (&self.repo, u64::MAX - self.at))]
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.text.origin]
    }
}
/// Before the identifier, where names of published vulnerabilities stand.
const OWN: &str = "ADV-";
impl Advice {
    pub fn subject(&self) -> String {
        format!("advisory:{}", self.id)
    }
    pub fn name(&self) -> String {
        format!("{OWN}{}", self.id)
    }
    /// What it says about each package, as what is published elsewhere says it.
    pub(crate) fn about(&self, e: Ecosystem, package: &str) -> Vec<packages::advisory::Advisory> {
        let of = |a: &&Affected| a.ecosystem == Some(e) && e.same_name(&a.name) == package;
        let ranges: Vec<Range> = self.text.affected.iter().filter(of).map(Affected::range).collect();
        if self.withdrawn.is_some() || ranges.is_empty() {
            return Vec::new();
        }
        vec![packages::advisory::Advisory {
            id: self.name(),
            aliases: vec![],
            package: package.to_owned(),
            summary: self.text.title.clone(),
            severity: self.text.severity,
            ranges,
            versions: vec![],
            published: packages::advisory::when(self.at),
        }]
    }
}
impl Affected {
    fn range(&self) -> Range {
        let from = self.from.clone().unwrap_or_else(|| "0".into());
        Range { from, fixed: Some(self.fixed.clone()), last: None }
    }
}
/// The identifier of the advisory with this name, if it is one of a repository here.
pub(crate) fn id_in(name: &str) -> Option<&str> {
    name.strip_prefix(OWN)
}

/// Keeps an advisory, and has every repository compared with it soon.
pub fn publish(tx: &mut Tx, a: &Advice) -> Result<(), Fault> {
    tx.as_system("whoever uses the package is told, whatever its publisher can see", |tx| {
        tx.put(a)?;
        for m in tx.list::<MadeOf>(&(), None, usize::MAX)?.items.into_iter().filter(|m| !m.files.is_empty()) {
            if tx.get::<ToCheck>(&m.repo)?.is_none() {
                tx.put(&ToCheck { repo: m.repo, same: true })?;
            }
        }
        Ok(())
    })
}
/// Removes some of what a repository that is gone published.
pub(crate) fn forget(tx: &mut Tx, repo: &str, most: usize) -> Result<usize, Fault> {
    let all = tx.by::<Advice>("repo", &(repo,), None, most)?.items;
    all.iter().try_for_each(|a| tx.remove(a))?;
    Ok(all.len())
}
