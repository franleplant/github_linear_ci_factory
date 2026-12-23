//! What whoever made a change still has to show, or to say that they could not (FAC-12).
//!
//! Each acceptance criterion of a ticket needs a check that ran on this version and passed, or a
//! word from someone who worked on the change on why there is none. The same goes for a recording
//! from before and after, when files that decide how something looks changed. Whether what is there
//! is strong enough for a merge is another question, which [`crate::policy`] answers.

use crate::claims::{Done, change, find, said};
use crate::intake::links;
use crate::model::*;
use crate::standing::{self, Judged, Pool, Support, WhyNot};
use kernel::record::index;
use kernel::trust::Origin;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Endings of files that decide how something looks.
const LOOKS: [&str; 16] = [
    ".css", ".scss", ".sass", ".less", ".html", ".htm", ".tsx", ".jsx", ".vue", ".svelte", ".svg", ".png", ".jpg",
    ".jpeg", ".gif", ".webp",
];

/// Someone who worked on a change says that nothing shows a claim there, and why.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimNotShown")]
pub struct NotShown {
    /// Such as `pull:12`.
    pub on: String,
    /// Empty when it is about the recording from before and after.
    pub claim: String,
    pub repo: String,
    #[serde(flatten)]
    pub said: Said,
}
impl Record for NotShown {
    const TABLE: &'static str = "claim_not_shown";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.on.clone(), self.claim.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("claim", (&self.repo, &self.claim))]
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.said.origin]
    }
}
pub(crate) fn not_shown(v: &View, on: &str, claim: &str) -> Result<Option<Said>, Fault> {
    Ok(v.get::<NotShown>(&(on.to_owned(), claim.to_owned()))?.map(|n| n.said))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct NotShownIn {
    /// Such as `pull:12`.
    pub on: String,
    /// The claim that nothing shows. Leave it out to say why there is no recording from before and after.
    #[serde(default)]
    pub claim: Option<String>,
    /// What was tried, and what it would take.
    #[serde(default)]
    pub why: String,
    /// Takes it back.
    #[serde(default)]
    pub undo: bool,
}
operation!(Say: NotShownIn => Done, "evidence.not_shown", "Say what is not shown", "Says that nothing shows a claim on a change you worked on, and why. Reviewers see it on the claim, which stays unsupported until there is evidence.");
impl Command for Say {
    fn run(tx: &mut Tx, i: NotShownIn) -> Result<Done, Fault> {
        let c = change(tx, &i.on)?;
        let place = Scope::repo(&c.repo);
        tx.allow(Action::Comment, &place)?;
        if !c.producers.contains(&tx.actor().member) {
            tx.require(&place, Level::Write)?;
        }
        let claim = match &i.claim {
            Some(id) => find(tx, &c.repo, id)?.id,
            None => String::new(),
        };
        if i.undo {
            let key = (c.subject.clone(), claim.clone());
            tx.as_system("who may say this was checked", |tx| {
                tx.get::<NotShown>(&key)?.map_or(Ok(()), |n| tx.remove(&n))
            })?;
        } else {
            let said = said(tx, &c.repo, &i.why, "Say why nothing shows it, and what it would take.")?;
            let n = NotShown { on: c.subject.clone(), claim: claim.clone(), repo: c.repo.clone(), said };
            tx.as_system("who may say this was checked", |tx| tx.put(&n))?;
        }
        // It belongs to the history of the claim, if it is about one.
        let about = if claim.is_empty() { c.subject.clone() } else { format!("claim:{claim}") };
        let e = SaidNotShown { repo: c.repo, on: c.subject, claim: i.claim.map(|_| claim), taken_back: i.undo };
        tx.emit(&place, &about, &e)?;
        Ok(Done {})
    }
}

/// A check ran on this version and passed, whoever ran it and whether or not a reviewer agrees yet.
fn passed(s: &Support) -> bool {
    s.result.is_some() && !s.against && matches!(s.why_not, None | Some(WhyNot::Reported | WhyNot::ModelOnly))
}
/// Whether this claim has nothing to show, and nobody said why.
fn is_owed(j: &Judged) -> bool {
    j.state.withdrawn.is_none() && j.not_shown.is_none() && !j.support.iter().any(passed)
}

/// What is still to be shown or explained on a change.
#[derive(Debug, Default, PartialEq)]
pub struct Owed {
    /// The ticket and identifier of each acceptance criterion.
    pub claims: Vec<(String, String)>,
    pub before_and_after: bool,
}
/// Only what the change's own tickets ask for, and nothing once it is merged or closed.
pub fn of(v: &View, on: &str) -> Result<Owed, Fault> {
    let Some(c) = (links(v)?.change)(v, on)?.filter(|c| c.open) else { return Ok(Owed::default()) };
    let pool = Pool::open(v, &c)?;
    let mut out = Owed::default();
    for t in (links(v)?.criteria)(v, &c.subject)? {
        let known = crate::claims::of_ticket(&t.ticket, &t.id, t.text);
        let j = standing::judge(v, &pool, known)?;
        if is_owed(&j) {
            out.claims.push((t.ticket, j.claim.id));
        }
    }
    let looks = |p: &String| LOOKS.iter().any(|end| p.to_lowercase().ends_with(end));
    out.before_and_after = standing::paths(&pool)?.iter().any(looks)
        && !crate::policy::has_before_and_after(&pool, true)
        && not_shown(v, &c.subject, "")?.is_none();
    Ok(out)
}
