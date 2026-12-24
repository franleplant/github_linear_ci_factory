//! What needs a look in every repository at once: properties that fail, became weaker or are no longer
//! checked, and open pull requests whose claims fail or that weaken a check (EV-23). How properties
//! stand is worked out when something that it rests on changes and kept, like [`crate::position`],
//! because judging every repository again would take too long for a page that people open first.

use crate::claims::{self, Known};
use crate::intake::links;
use crate::model::{Claim, Point, Shown};
use crate::position::{self, Position};
use crate::standing::{self, Judged, Pool};
use kernel::tx::Page;
use kernel::{Fault, Query, Record, Scope, Tx, View};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How many of the properties and pull requests that need a look are named for each repository.
const NAMED: usize = 5;
/// How many changes that merged lately are looked at in each repository.
const LATELY: usize = 50;

/// How one property stands on the main branch, next to how it stood before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holds {
    pub claim: String,
    pub standing: Shown,
    pub weaker: bool,
    pub stopped: bool,
}
impl Holds {
    /// `history` is how it stood on the main branch, newest first.
    pub fn new(now: &Judged, history: &[Point]) -> Self {
        let is = now.standing;
        let better = |p: &Point| (p.standing.supported && !is.supported) || p.standing.strength > is.strength;
        let current = now.support.iter().any(|s| s.result.as_ref().is_some_and(|r| r.current));
        let ever = now.support.iter().any(|s| s.result.is_some()) || history.iter().any(|p| p.standing.supported);
        Holds {
            claim: now.claim.id.clone(),
            standing: is,
            // A failure is worse than weaker.
            weaker: !is.failing && history.iter().any(better),
            stopped: ever && !current && now.reviews.iter().all(|r| !r.counts),
        }
    }
    fn needs_look(&self) -> bool {
        self.standing.failing || self.weaker || self.stopped
    }
}

/// How the properties of a repository stood when that was last worked out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllHold {
    pub repo: String,
    pub properties: Vec<Holds>,
}
impl Record for AllHold {
    const TABLE: &'static str = "evidence_overview";
    type Key = (String,);
    fn key(&self) -> Self::Key {
        (self.repo.clone(),)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// Keeps how all properties of a repository stand. Their points have to be noted before.
pub fn note(tx: &mut Tx, repo: &str, judged: &[Judged]) -> Result<(), Fault> {
    let new = AllHold { repo: repo.into(), properties: compare(tx, repo, judged)? };
    if tx.get::<AllHold>(&(repo.to_owned(),))?.as_ref() == Some(&new) { Ok(()) } else { tx.put(&new) }
}
fn compare(v: &View, repo: &str, judged: &[Judged]) -> Result<Vec<Holds>, Fault> {
    judged.iter().map(|j| Ok(Holds::new(j, &history(v, repo, &j.claim.id)?))).collect()
}
/// How a property stood on the main branch, newest first.
pub fn history(v: &View, repo: &str, claim: &str) -> Result<Vec<Point>, Fault> {
    Ok(v.list::<Point>(&(repo, claim), None, 50)?.items)
}
fn stands(v: &View, repo: &str) -> Result<Vec<Holds>, Fault> {
    if let Some(kept) = v.get::<AllHold>(&(repo.to_owned(),))? {
        return Ok(kept.properties);
    }
    // Nothing changed since this began to be kept.
    let all = v.list::<Claim>(&(repo,), None, usize::MAX)?.items;
    let all: Vec<Known> = all.into_iter().filter(|c| c.on().is_none()).map(Known::from).collect();
    let main = if all.is_empty() { None } else { standing::main(v, repo)? };
    let Some(main) = main else { return Ok(vec![]) };
    let pool = Pool::open(v, &main)?;
    let mut judged = Vec::new();
    for k in all {
        if claims::state(v, repo, &k.id)?.withdrawn.is_none() {
            judged.push(standing::judge(v, &pool, k)?);
        }
    }
    compare(v, repo, &judged)
}

/// A property that fails, became weaker, or is no longer checked.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PropertyToLookAt")]
pub struct Property {
    pub claim: String,
    pub text: String,
    pub standing: Shown,
    /// It was better supported before.
    pub weaker: bool,
    /// Something was linked to it and gives no current result any more.
    pub stopped: bool,
}
/// An open pull request with claims that fail, or that weakens checks.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullToLookAt")]
pub struct Pull {
    /// Such as `pull:12`.
    pub on: String,
    pub title: String,
    pub position: Position,
}
/// How the evidence of one repository stands. A property that fails is not also counted as weaker.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RepositoryEvidence")]
pub struct Overview {
    pub repo: String,
    pub name: String,
    /// What it says always holds. The next numbers are about these, on the main branch.
    pub properties: u32,
    pub supported: u32,
    pub failing: u32,
    pub weaker: u32,
    pub stopped: u32,
    /// Properties that fail, became weaker or are no longer checked.
    pub to_look_at: u32,
    /// The first few of those, worst first. The property catalog has all of them.
    pub look_at: Vec<Property>,
    /// Open pull requests with claims that fail, or that weaken checks.
    pub pulls_to_look_at: u32,
    /// The first few of those, worst first.
    pub pulls: Vec<Pull>,
    /// Changes that merged within the last week, among the newest 50.
    pub merged: u32,
    /// Those of them that claim nothing, so that nobody can tell whether they do what they should.
    pub silent: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EvidenceOverviewIn")]
pub struct OverviewIn {
    #[serde(default)]
    pub after: Option<String>,
}
operation!(Look: OverviewIn => Page<Overview>, "evidence.overview", "Evidence overview", "For each repository you can read, by name: how many of the things it says always hold are supported, which of them fail, became weaker or are no longer checked, which open pull requests have failing claims or weaken a check, and how many changes merged lately without claiming anything.");
impl Query for Look {
    fn run(v: &View, i: OverviewIn) -> Result<Page<Overview>, Fault> {
        let page = (links(v)?.repositories)(v, i.after)?;
        let mut items = Vec::new();
        for r in page.items {
            items.push(overview(v, r.id, r.name)?);
        }
        Ok(Page { items, next: page.next })
    }
}

fn overview(v: &View, repo: String, name: String) -> Result<Overview, Fault> {
    let all = stands(v, &repo)?;
    let count = |f: fn(&Holds) -> bool| all.iter().filter(|h| f(h)).count() as u32;
    let mut worst: Vec<&Holds> = all.iter().filter(|h| h.needs_look()).collect();
    worst.sort_by_key(|h| (!h.standing.failing, !h.weaker));
    let mut look_at = Vec::new();
    for h in worst.iter().take(NAMED) {
        if let Some(c) = v.get::<Claim>(&(repo.clone(), h.claim.clone()))? {
            let (weaker, stopped) = (h.weaker, h.stopped);
            look_at.push(Property { claim: c.id, text: c.text, standing: h.standing, weaker, stopped });
        }
    }
    let l = links(v)?;
    let mut changes = Vec::new();
    for on in (l.open)(v, &repo)? {
        if let Some(p) = position::of(v, &on)?.filter(|p| p.failing + p.weakened > 0) {
            changes.push((on, p));
        }
    }
    changes.sort_by_key(|(_, p)| std::cmp::Reverse((p.failing, p.weakened)));
    let pulls_to_look_at = changes.len() as u32;
    let mut pulls = Vec::new();
    for (on, position) in changes.into_iter().take(NAMED) {
        if let Some(title) = (l.title)(v, &on)? {
            pulls.push(Pull { on, title, position });
        }
    }
    let merged = (l.merged)(v, &repo, LATELY)?;
    let mut silent = 0;
    for on in &merged {
        silent += u32::from(position::of(v, on)?.is_none_or(|p| p.claims + p.claims_not_shown == 0));
    }
    Ok(Overview {
        merged: merged.len() as u32,
        silent,
        properties: all.len() as u32,
        supported: count(|h| h.standing.supported),
        failing: count(|h| h.standing.failing),
        weaker: count(|h| h.weaker),
        stopped: count(|h| h.stopped),
        to_look_at: worst.len() as u32,
        look_at,
        pulls_to_look_at,
        pulls,
        repo,
        name,
    })
}
