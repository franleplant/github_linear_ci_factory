//! How the evidence of a pull request stands, in one short sentence, for lists and for whether it is
//! ready (EV-2, PR-1, PR-4). It is worked out whenever something that it rests on changes and kept,
//! because judging all evidence again for every line of a list would take too long.

use crate::intake::links;
use crate::links::Change;
use crate::model::{Basis, WarningAccepted};
use crate::page;
use crate::policy;
use crate::standing::{self, Judged, Pool};
use crate::weakened;
use kernel::{Fault, Record, Scope, Tx, View};
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How the claims of a pull request stand, and how many of its checks became weaker.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EvidencePosition")]
pub struct Position {
    /// In a few words, such as "4 of 5 claims supported, 1 failing".
    pub summary: String,
    /// Claims that you can see. The numbers below are about these.
    pub claims: u32,
    /// More claims, of tickets that you cannot see. They count all the same.
    pub claims_not_shown: u32,
    pub failing: u32,
    pub supported: u32,
    /// Supported, but no independent reviewer accepted that the evidence fits the claim.
    pub not_reviewed: u32,
    /// Only said, with nothing that counts to show it.
    pub asserted: u32,
    pub disputed: u32,
    /// Supported only by checks that pass without the change too, which nobody accepted.
    #[serde(default)]
    pub idle: u32,
    /// Checks that the change weakens, as long as nobody accepted that.
    pub weakened: u32,
    /// There are claims, you can see all of them, each is supported by something that would notice if
    /// the change were missing, as far as that is known, and no check became weaker.
    pub good: bool,
}

/// What is kept of one claim: only what the counts need, and where it comes from if a ticket asks for
/// it, since not everyone may see that ticket.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stands {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<(String, String)>,
    pub failing: bool,
    pub supported: bool,
    pub matched: bool,
    pub disputed: bool,
    #[serde(default)]
    pub idle: bool,
}
impl From<&Judged> for Stands {
    fn from(j: &Judged) -> Self {
        let ticket = match &j.claim.from {
            Basis::Ticket { ticket, criterion } => Some((ticket.clone(), criterion.clone())),
            _ => None,
        };
        let s = &j.standing;
        let (failing, supported, matched) = (s.failing, s.supported, s.matched);
        Stands { ticket, failing, supported, matched, disputed: j.state.disputed.is_some(), idle: j.idle }
    }
}

/// How a pull request stood when that was last worked out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stood {
    pub on: String,
    pub repo: String,
    pub base: Option<Oid>,
    pub head: Oid,
    /// What its code weakens, by identity and by what it is about. It stays the same for as long as
    /// both versions do, so it is not looked for again.
    pub weaker: Vec<(String, String)>,
    /// How many of those, and of checks that no longer run, nobody accepted.
    pub weakened: u32,
    pub claims: Vec<Stands>,
}
impl Record for Stood {
    const TABLE: &'static str = "evidence_position";
    type Key = (String,);
    fn key(&self) -> Self::Key {
        (self.on.clone(),)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// Works out again how a pull request stands. Call it when its commits, its claims, its evidence or
/// what it goes into changed.
pub fn note(tx: &mut Tx, on: &str) -> Result<(), Fault> {
    tx.as_system("how a pull request stands does not depend on who changed something", |tx| {
        let Some(c) = (links(tx)?.change)(tx, on)? else { return Ok(()) };
        let old = tx.get::<Stood>(&(on.to_owned(),))?;
        let new = work_out(tx, &c, old.as_ref())?;
        if old.as_ref() == Some(&new) { Ok(()) } else { tx.put(&new) }
    })
}
fn work_out(v: &View, c: &Change, old: Option<&Stood>) -> Result<Stood, Fault> {
    let pool = Pool::open(v, c)?;
    let claims = standing::of(v, &pool, &standing::paths(&pool)?)?;
    let weaker = match old.filter(|o| (o.base, o.head) == (c.base, c.head)) {
        Some(o) => o.weaker.clone(),
        None => {
            let found = weakened::warnings(&page::diff(&pool)?);
            found.into_iter().map(|w| (policy::identity(&w), w.about)).collect()
        }
    };
    let said: Vec<&str> = weaker.iter().map(|w| w.1.as_str()).collect();
    let stopped = page::stopped(v, &pool, &said)?;
    let all = weaker.iter().map(|w| w.0.clone()).chain(stopped.iter().map(policy::identity));
    let mut weakened = 0;
    for id in all {
        weakened += u32::from(v.get::<WarningAccepted>(&(c.repo.clone(), c.subject.clone(), id))?.is_none());
    }
    Ok(Stood {
        on: c.subject.clone(),
        repo: c.repo.clone(),
        base: c.base,
        head: c.head,
        weaker,
        weakened,
        claims: claims.iter().map(Stands::from).collect(),
    })
}

/// How the pull request `on` stands, as far as the reader may see it. Nothing if it may not be seen.
/// One that has been merged or closed stays as it was then.
pub fn of(v: &View, on: &str) -> Result<Option<Position>, Fault> {
    let stood = match v.get::<Stood>(&(on.to_owned(),))? {
        Some(s) => s,
        // It has not changed since this began to be kept.
        None => match (links(v)?.change)(v, on)? {
            Some(c) => v.as_system("what the reader may not see is left out below", |v| work_out(v, &c, None))?,
            None => return Ok(None),
        },
    };
    let criterion = links(v)?.criterion;
    let mut seen: BTreeMap<&(String, String), bool> = BTreeMap::new();
    let mut claims = Vec::new();
    for s in &stood.claims {
        let shown = match &s.ticket {
            None => true,
            Some(t) => match seen.get(t) {
                Some(known) => *known,
                None => {
                    let known = criterion(v, &t.0, &t.1)?.is_some();
                    seen.insert(t, known);
                    known
                }
            },
        };
        if shown {
            claims.push(s);
        }
    }
    let hidden = stood.claims.len() - claims.len();
    Ok(Some(position(claims, hidden as u32, stood.weakened)))
}

/// The same from claims that were just judged.
pub fn position<'a>(claims: impl IntoIterator<Item = &'a Stands>, hidden: u32, weakened: u32) -> Position {
    let mut p = Position { claims_not_shown: hidden, weakened, ..Position::default() };
    for c in claims {
        p.claims += 1;
        p.failing += u32::from(c.failing);
        p.supported += u32::from(c.supported);
        p.not_reviewed += u32::from(c.supported && !c.matched);
        p.asserted += u32::from(!c.failing && !c.supported);
        p.disputed += u32::from(c.disputed);
        p.idle += u32::from(c.idle);
    }
    p.good = p.claims > 0 && p.supported == p.claims && hidden == 0 && weakened == 0 && p.idle == 0;
    p.summary = words(&p);
    p
}
fn words(p: &Position) -> String {
    let mut out = match (p.claims, p.supported) {
        (0, _) if p.claims_not_shown > 0 => vec![],
        (0, _) => vec!["No claims".to_owned()],
        (1, 1) => vec!["Its claim is supported".into()],
        (1, _) if p.failing == 1 => vec!["Its claim is failing".into()],
        (1, _) => vec!["Its claim is only asserted".into()],
        (n, s) if n == s => vec![format!("All {n} claims supported")],
        (n, s) => vec![format!("{s} of {n} claims supported")],
    };
    if p.claims > 1 && p.failing > 0 {
        out.push(format!("{} failing", p.failing));
    }
    if p.idle > 0 {
        out.push(if p.claims == 1 {
            "but its test passes without the change too".into()
        } else {
            format!("{} by tests that pass without the change too", p.idle)
        });
    } else if p.not_reviewed > 0 {
        out.push(if p.claims == 1 { "match not reviewed".into() } else { format!("{} not reviewed", p.not_reviewed) });
    }
    if p.claims_not_shown > 0 {
        let one = p.claims_not_shown == 1;
        out.push(format!("{} {} you cannot see", p.claims_not_shown, if one { "claim" } else { "claims" }));
    }
    if p.weakened > 0 {
        out.push(format!("{} {} weaker", p.weakened, if p.weakened == 1 { "check" } else { "checks" }));
    }
    out.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim_of(supported: bool) -> Stands {
        Stands { ticket: None, failing: false, supported, matched: false, disputed: false, idle: false }
    }

    #[test]
    fn green_only_when_nothing_is_left_to_look_at() {
        let kinds = [(true, false, false), (false, true, true), (false, true, false), (false, false, false)];
        let claim = |k: usize| {
            let (failing, supported, matched) = kinds[k];
            Stands { ticket: None, failing, supported, matched, disputed: false, idle: false }
        };
        let mut good = 0;
        // None to three claims of each kind, with and without some that are hidden or weaker.
        for code in 0..4_usize.pow(4) * 4 {
            let count = |k: usize| code / 4_usize.pow(k as u32) % 4;
            let claims: Vec<Stands> = (0..4).flat_map(|k| vec![claim(k); count(k)]).collect();
            let (hidden, weakened) = ((code / 256 % 2) as u32, (code / 512) as u32);
            let p = position(&claims, hidden, weakened);
            let clean = !claims.is_empty() && count(0) + count(3) == 0 && hidden + weakened == 0;
            assert_eq!(p.good, clean, "{p:?}");
            assert_eq!(p.failing + p.supported + p.asserted, p.claims, "{p:?}");
            // Whatever is in the way of green is in the words.
            assert_eq!(p.summary.contains("failing"), count(0) > 0, "{p:?}");
            assert_eq!(p.summary.contains("reviewed"), count(2) > 0, "{p:?}");
            assert_eq!(p.summary.contains("cannot see"), hidden > 0, "{p:?}");
            assert_eq!(p.summary.contains("weaker"), weakened > 0, "{p:?}");
            let all = p.summary.contains("All") || p.summary.contains("is supported");
            assert_eq!(all, p.claims > 0 && p.supported == p.claims, "{p:?}");
            good += u32::from(p.good);
        }
        assert_eq!(good, 15);
        let idle = Stands { idle: true, ..claim_of(true) };
        let p = position(&[idle], 0, 0);
        assert!(!p.good && p.summary.contains("without the change"), "{p:?}");
        assert_eq!(position(&[], 0, 0).summary, "No claims");
    }
}
