//! What a repository is made of, and which of it is known to be vulnerable.

use super::{find, to_change};
use crate::advice::Advice;
use crate::parts::{self, Advised, DismissedAs, Lock, MadeOf, Stand, Vulnerability};
use kernel::*;
use packages::Ecosystem;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DependenciesIn {
    pub repo: String,
    /// Only packages with this in their name.
    #[serde(default)]
    pub search: Option<String>,
    /// Only packages with this license, as given by `licenses`. An empty text is for those whose
    /// license is not known.
    #[serde(default)]
    pub license: Option<String>,
    /// Only packages that a file of the repository asks for by name.
    #[serde(default)]
    pub direct: bool,
    /// How many to leave out from the start.
    #[serde(default)]
    pub skip: usize,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Dependency {
    pub ecosystem: Ecosystem,
    pub name: String,
    pub version: String,
    /// Asked for by the repository itself, and not only by another package. Absent if its files do
    /// not say.
    pub direct: Option<bool>,
    /// As the package says, such as `MIT OR Apache-2.0`. Absent if it is not known.
    pub license: Option<String>,
    /// The files that name it.
    pub files: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LicenseCount {
    /// Empty for those whose license is not known.
    pub license: String,
    pub packages: usize,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PackageFile {
    pub path: String,
    pub packages: usize,
    /// It is not as its tool writes it, so nothing is known about what it names.
    pub unreadable: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DependenciesOut {
    /// At most 100, by name.
    pub items: Vec<Dependency>,
    /// How many fit what was asked for.
    pub total: usize,
    /// Over all packages, the most frequent first.
    pub licenses: Vec<LicenseCount>,
    /// Those that were read, on the default branch.
    pub files: Vec<PackageFile>,
    /// The code changed, and this is from before.
    pub reading: bool,
}
operation!(Dependencies: DependenciesIn => DependenciesOut, "code.dependencies", "Dependencies", "The packages that the default branch uses, with their versions and licenses, from the lock files in it. Reads Cargo, npm, pnpm, Yarn, Go, Python, Ruby, PHP, NuGet, Gradle and Maven files.");
impl Query for Dependencies {
    fn run(v: &View, i: DependenciesIn) -> Result<DependenciesOut, Fault> {
        const PAGE: usize = 100;
        let repo = find(v, &i.repo)?;
        let mut all: BTreeMap<(String, Ecosystem, String), Dependency> = BTreeMap::new();
        let mut files = Vec::new();
        for l in v.list::<Lock>(&(&repo.id,), None, usize::MAX)?.items {
            files.push(PackageFile { path: l.path.clone(), packages: l.packages.len(), unreadable: l.unreadable });
            for p in l.packages.into_iter().map(|u| u.package) {
                let at = all.entry((p.name.clone(), p.ecosystem, p.version.clone()));
                let at = at.or_insert_with(|| Dependency {
                    ecosystem: p.ecosystem,
                    name: p.name,
                    version: p.version,
                    direct: None,
                    license: None,
                    files: vec![],
                });
                at.direct = at.direct.max(p.direct);
                at.license = at.license.take().or(p.license);
                at.files.push(l.path.clone());
            }
        }
        let mut licenses: BTreeMap<String, usize> = BTreeMap::new();
        for d in all.values() {
            *licenses.entry(d.license.clone().unwrap_or_default()).or_default() += 1;
        }
        let mut licenses: Vec<LicenseCount> =
            licenses.into_iter().map(|(license, packages)| LicenseCount { license, packages }).collect();
        licenses.sort_by_key(|l| std::cmp::Reverse(l.packages));
        let words = i.search.unwrap_or_default().trim().to_lowercase();
        let fits = |d: &Dependency| {
            d.name.to_lowercase().contains(&words)
                && i.license.as_ref().is_none_or(|l| d.license.as_deref().unwrap_or_default() == l)
                && (!i.direct || d.direct == Some(true))
        };
        let found: Vec<Dependency> = all.into_values().filter(fits).collect();
        Ok(DependenciesOut {
            total: found.len(),
            items: found.into_iter().skip(i.skip).take(PAGE).collect(),
            licenses,
            files,
            reading: parts::is_waiting(v, &repo.id)?,
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct VulnerabilitiesIn {
    pub repo: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct VulnerabilitiesOut {
    /// Those that need something done come first, the worst before the others.
    pub items: Vec<Vulnerability>,
    /// How far what is published is known, for each place that packages come from.
    pub stands: Vec<Stand>,
    /// Something changed, and is not compared yet.
    pub checking: bool,
    /// Whether any file names packages.
    pub has_packages: bool,
}
operation!(Vulnerabilities: VulnerabilitiesIn => VulnerabilitiesOut, "code.vulnerabilities", "Known vulnerabilities", "Published vulnerabilities in the versions of packages that the default branch uses, with the version that fixes each. Compared again every hour with what was published since, and whenever the code changes. Needs write access.");
impl Query for Vulnerabilities {
    fn run(v: &View, i: VulnerabilitiesIn) -> Result<VulnerabilitiesOut, Fault> {
        let repo = find(v, &i.repo)?;
        v.require(&repo.scope(), Level::Write)?;
        let mut items = v.list::<Vulnerability>(&(&repo.id,), None, usize::MAX)?.items;
        items.sort_by_key(|x| {
            let rank = (x.gone_at.is_some(), x.dismissed.is_some());
            (rank, std::cmp::Reverse(x.severity), x.package.clone(), x.id.clone())
        });
        for x in &mut items {
            // Whoever uses a package is told that it is vulnerable, and not what a repository says to its
            // own readers.
            if let Some(id) = &x.advisory
                && v.get::<Advice>(id)?.is_none()
            {
                x.advisory = None;
                x.summary = "The advisory is in a repository that you cannot read.".into();
            }
        }
        // Enough to say what was done lately.
        const GONE: usize = 20;
        let still = items.iter().filter(|x| x.gone_at.is_none()).count();
        items[still..].sort_by_key(|x| std::cmp::Reverse(x.gone_at));
        items.truncate(still + GONE);
        let locks = v.list::<Lock>(&(&repo.id,), None, usize::MAX)?.items;
        let used: BTreeSet<Ecosystem> = locks.iter().flat_map(|l| &l.packages).map(|u| u.package.ecosystem).collect();
        let known = v.as_system("says nothing about anyone's code", |v| v.get::<Advised>(&()))?.unwrap_or_default();
        let stand = |&e: &Ecosystem| {
            let known = known.stands.iter().find(|s| s.ecosystem == e).cloned();
            known.unwrap_or(Stand { ecosystem: e, at: None, problem: None })
        };
        Ok(VulnerabilitiesOut {
            items,
            stands: used.iter().map(stand).collect(),
            checking: parts::is_waiting(v, &repo.id)?,
            has_packages: v.get::<MadeOf>(&repo.id)?.is_some_and(|m| !m.files.is_empty()),
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DismissIn {
    pub repo: String,
    /// Its `id`, from `code.vulnerabilities`.
    pub vulnerability: String,
    /// Why it does no harm here, such as that the part with the problem is never used.
    pub reason: String,
}
fn one(tx: &Tx, repo: &crate::Repo, id: &str) -> Result<Vulnerability, Fault> {
    tx.get(&(repo.id.clone(), id.trim().to_owned()))?.ok_or_else(|| Fault::not_found("such vulnerability"))
}
operation!(Dismiss: DismissIn => Vulnerability, "code.dismiss_vulnerability", "Dismiss vulnerability", "Says that a known vulnerability does no harm in this repository, with a reason that stays on record. It stays dismissed when the version changes. Needs write access.");
impl Command for Dismiss {
    fn run(tx: &mut Tx, i: DismissIn) -> Result<Vulnerability, Fault> {
        let repo = to_change(tx, &i.repo, Level::Write)?;
        let x = one(tx, &repo, &i.vulnerability)?;
        let reason = i.reason.trim();
        if reason.is_empty() || reason.len() > 2000 {
            return Err(Fault::invalid("Say why it does no harm here, in up to 2,000 characters."));
        }
        if x.gone_at.is_some() {
            return Err(Fault::conflict("No vulnerable version is used any more, so there is nothing to dismiss."));
        }
        let dismissed = Some(DismissedAs { by: tx.actor().author(), at: tx.now(), reason: reason.into() });
        let x = Vulnerability { dismissed, ..x };
        tx.put(&x)?;
        let e = crate::model::VulnerabilityDismissed { repo: repo.id.clone(), vulnerability: x.id.clone() };
        tx.emit(&repo.scope(), &repo.subject(), &e)?;
        Ok(x)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UndismissIn {
    pub repo: String,
    /// Its `id`, from `code.vulnerabilities`.
    pub vulnerability: String,
}
operation!(Undismiss: UndismissIn => Vulnerability, "code.undismiss_vulnerability", "Take back dismissal", "Puts a dismissed vulnerability back among those that need something done. Needs write access.");
impl Command for Undismiss {
    fn run(tx: &mut Tx, i: UndismissIn) -> Result<Vulnerability, Fault> {
        let repo = to_change(tx, &i.repo, Level::Write)?;
        let x = Vulnerability { dismissed: None, ..one(tx, &repo, &i.vulnerability)? };
        tx.put(&x)?;
        Ok(x)
    }
}
