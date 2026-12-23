//! Which files can match a pattern at all, by the letters they have.

use crate::{low, three};
use regex_syntax::ParserBuilder;
use regex_syntax::hir::{Class, Hir, HirKind};
use std::collections::BTreeSet;

/// What a file needs to have for a pattern to match in it. It may need more, and never less.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Plan {
    /// Every file could match.
    Any,
    /// These three letters, one after the other, in its text or in what [`Of`] says.
    Three(u32),
    All(Vec<Plan>),
    One(Vec<Plan>),
}

/// Where letters are looked for besides the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Of {
    Names = 1 << 24,
    Path = 2 << 24,
}
/// Every three letters of a name or a path. It is made small first, as those who compare them do.
pub(crate) fn letters_of(of: Of, text: &str) -> impl Iterator<Item = u32> {
    let small = text.to_lowercase().into_bytes();
    let all: Vec<u32> = small.windows(3).filter(|w| w.iter().all(u8::is_ascii)).map(|w| three(w) | of as u32).collect();
    all.into_iter()
}

impl Plan {
    /// Files that define a name with this in it.
    pub fn name(part: &str) -> Plan {
        Plan::all(letters_of(Of::Names, part).map(Plan::Three))
    }
    /// Files that have this in their path.
    pub fn path(part: &str) -> Plan {
        Plan::all(letters_of(Of::Path, part).map(Plan::Three))
    }
    pub fn all(parts: impl IntoIterator<Item = Plan>) -> Plan {
        let mut set = BTreeSet::new();
        for p in parts {
            match p {
                Plan::Any => {}
                Plan::All(inner) => set.extend(inner),
                other => drop(set.insert(other)),
            }
        }
        let mut all: Vec<Plan> = set.into_iter().collect();
        match all.len() {
            0 => Plan::Any,
            1 => all.remove(0),
            _ => Plan::All(all),
        }
    }
    pub fn one(parts: impl IntoIterator<Item = Plan>) -> Plan {
        let mut set: BTreeSet<Plan> = parts.into_iter().collect();
        if set.contains(&Plan::Any) || set.is_empty() {
            return Plan::Any;
        }
        if set.len() == 1 {
            return set.pop_first().unwrap_or(Plan::Any);
        }
        Plan::One(set.into_iter().collect())
    }
    /// For one text. Letters outside ASCII can have a small form with other bytes, so what has
    /// them is not relied on.
    fn text(t: &[u8]) -> Plan {
        Plan::all(t.windows(3).filter(|w| w.iter().all(u8::is_ascii)).map(|w| Plan::Three(three(w))))
    }
    /// For a regular expression, as [`crate::Query`] uses it. Nothing if it is not one.
    pub fn pattern(p: &str, any_case: bool) -> Option<Plan> {
        let mut b = ParserBuilder::new();
        let hir = b.case_insensitive(any_case).multi_line(true).utf8(false).build().parse(p).ok()?;
        Some(of(&hir).plan())
    }
}

/// How many different texts one part of a pattern can be before that is not kept track of.
const MOST: usize = 64;
/// What a part of a pattern can match: exactly these texts, or anything that meets the plan.
enum Part {
    Exactly(Vec<Vec<u8>>),
    Like(Plan),
}
impl Part {
    fn plan(self) -> Plan {
        match self {
            Part::Exactly(all) => Plan::one(all.iter().map(|t| Plan::text(t))),
            Part::Like(p) => p,
        }
    }
}
fn letters(c: &Class) -> Option<Vec<Vec<u8>>> {
    let mut out = BTreeSet::new();
    match c {
        Class::Unicode(u) => {
            for r in u.ranges() {
                if u32::from(r.end()) - u32::from(r.start()) > MOST as u32 {
                    return None;
                }
                for c in r.start()..=r.end() {
                    out.insert(c.to_string().into_bytes().into_iter().map(low).collect());
                }
            }
        }
        Class::Bytes(b) => {
            for r in b.ranges() {
                out.extend((r.start()..=r.end()).map(|b| vec![low(b)]));
            }
        }
    }
    (out.len() <= 8).then(|| out.into_iter().collect())
}
fn of(h: &Hir) -> Part {
    match h.kind() {
        HirKind::Empty | HirKind::Look(_) => Part::Exactly(vec![vec![]]),
        HirKind::Literal(l) => Part::Exactly(vec![l.0.to_vec()]),
        HirKind::Class(c) => letters(c).map_or(Part::Like(Plan::Any), Part::Exactly),
        HirKind::Capture(c) => of(&c.sub),
        HirKind::Repetition(r) if r.min == 1 && r.max == Some(1) => of(&r.sub),
        HirKind::Repetition(r) if r.min >= 1 => Part::Like(of(&r.sub).plan()),
        HirKind::Repetition(_) => Part::Like(Plan::Any),
        HirKind::Alternation(all) => {
            let parts: Vec<Part> = all.iter().map(of).collect();
            let count: usize = parts.iter().map(|p| if let Part::Exactly(e) = p { e.len() } else { MOST + 1 }).sum();
            if count <= MOST {
                let texts = parts.into_iter().flat_map(|p| if let Part::Exactly(e) = p { e } else { vec![] });
                return Part::Exactly(texts.collect());
            }
            Part::Like(Plan::one(parts.into_iter().map(Part::plan)))
        }
        HirKind::Concat(all) => {
            let mut plans = Vec::new();
            // What the last few parts together can be.
            let mut now: Vec<Vec<u8>> = vec![vec![]];
            for h in all {
                match of(h) {
                    Part::Exactly(next) if now.len() * next.len() <= MOST => {
                        now = now.iter().flat_map(|a| next.iter().map(|b| [a.as_slice(), b].concat())).collect();
                    }
                    other => {
                        plans.push(Part::Exactly(std::mem::replace(&mut now, vec![vec![]])).plan());
                        match other {
                            Part::Exactly(e) => now = e,
                            Part::Like(p) => plans.push(p),
                        }
                    }
                }
            }
            if plans.is_empty() {
                return Part::Exactly(now);
            }
            plans.push(Part::Exactly(now).plan());
            Part::Like(Plan::all(plans))
        }
    }
}
