//! What kinds of machine there are, and whether anyone provides the one that a step asks for (CI-22).

use crate::definition::{Kind, Size, Step};
use crate::engine::{Attempt, Doing};
use crate::in_code::Repositories;
use crate::model::*;
use crate::runners::Machine;
use kernel::*;
use rules::machines::{Asks, Has, Offer, can_do, is_of_kind, offer};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const X86: &str = "linux-x86_64";
pub const ARM: &str = "linux-arm64";

/// What a machine says about itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MachineIs")]
pub struct Is {
    /// `linux`, `macos` or `windows`.
    pub system: String,
    /// `x86_64` or `arm64`.
    pub processor: String,
    pub processors: u64,
    /// In MB.
    pub memory: u64,
    /// Commands run on it directly, and no container shuts them in. Such a machine only gets steps of
    /// workflows that may do that, by `may.directly`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bare: bool,
}
impl Is {
    /// By which steps ask for it, such as `linux-arm64`.
    pub fn kind(&self) -> String {
        format!("{}-{}", self.system, self.processor)
    }
    pub fn is_sound(&self) -> bool {
        let good = |s: &str| {
            (1..=20).contains(&s.len()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        };
        good(&self.system) && good(&self.processor) && self.processors > 0 && self.memory > 0
    }
}

/// Every name by which a step can ask for this machine, its group first.
fn names(m: &Machine) -> BTreeSet<String> {
    let group = Some(m.group.clone()).filter(|g| !g.is_empty());
    group.into_iter().chain(m.is.as_ref().map(Is::kind)).collect()
}
fn seen_by(m: &Machine, kind: &str) -> Has {
    Has {
        named: names(m).contains(kind),
        usual: m.is.as_ref().is_none_or(|i| i.system == "linux" && !i.bare),
        bare: is_bare(m),
        processors: m.is.as_ref().map(|i| i.processors),
        megabytes: m.is.as_ref().map(|i| i.memory),
    }
}
pub(crate) fn is_bare(m: &Machine) -> bool {
    m.is.as_ref().is_some_and(|i| i.bare)
}
fn asks(kind: &str, size: Size, directly: bool) -> Asks {
    let (processors, gigabytes) = size.holds();
    // A machine with 16 GB says a little less, because its system keeps some for itself.
    Asks { names: !kind.is_empty(), directly, processors, megabytes: gigabytes * 900 }
}

/// Where a machine that belongs to one place works: there, and in the private copies of a repository.
fn works_at(v: &View, place: &Scope) -> Result<Vec<Scope>, Fault> {
    let copies = v.service::<Repositories>().map_or(Ok(Vec::new()), |r| r.0.private_copies(v, place))?;
    Ok(std::iter::once(place.clone()).chain(copies).collect())
}

/// The step this machine should do next: what asks for its group first, then for its kind, and then what
/// asks for nothing. Reads only the first of each, because every idle machine asks all the time.
pub(crate) fn next(v: &View, m: &Machine) -> Result<Option<StepRun>, Fault> {
    let group = Some(m.group.clone()).filter(|g| !g.is_empty());
    let places = if m.place == Scope::org() { Vec::new() } else { works_at(v, &m.place)? };
    let kind = m.is.as_ref().map(Is::kind).filter(|k| *k != m.group);
    for kind in group.into_iter().chain(kind).chain([String::new()]) {
        let mut first: Option<StepRun> = None;
        for size in [Size::Small, Size::Medium, Size::Large] {
            if !can_do(asks(&kind, size, true), seen_by(m, &kind)) {
                continue;
            }
            // Those that may run directly are in lists of their own, too.
            let (all, there) =
                if is_bare(m) { ("offered_direct", "offered_direct_at") } else { ("offered_size", "offered_size_at") };
            let mut found = Vec::new();
            if m.place == Scope::org() {
                found = v.by::<StepRun>(all, &(&kind, size.processors()), None, 1)?.items;
            }
            for place in &places {
                let at = (&kind, &place.0, size.processors());
                found.extend(v.by::<StepRun>(there, &at, None, 1)?.items);
            }
            first = first.into_iter().chain(found).min_by_key(|s| s.offered);
        }
        if first.is_some() {
            return Ok(first);
        }
    }
    Ok(None)
}

/// The machines that work for a place.
fn here(v: &View, place: &Scope) -> Result<Vec<Machine>, Fault> {
    let of = |p: &Scope| Ok::<_, Fault>(v.by::<Machine>("place", &(&p.0,), None, usize::MAX)?.items);
    let mut all = of(&Scope::org())?;
    if *place != Scope::org() {
        all.extend(of(place)?);
        // A private copy has those of the original.
        let original = v.service::<Repositories>().map_or(Ok(None), |r| r.0.private_copy_of(v, place))?;
        all.extend(original.map_or(Ok(Vec::new()), |p| of(&p))?);
    }
    Ok(all)
}

/// Why a step may not run directly on a machine, where no container shuts it in.
fn not_directly(doing: &Doing, step: &Step) -> Option<String> {
    let kind = step.machines.as_deref().unwrap_or_default();
    Some(match step.kind() {
        Kind::Command if doing.run.behind.is_some() => {
            "Previews and terminals need a machine that runs steps in containers.".into()
        }
        Kind::Command if step.image.is_some() || !step.services.is_empty() => {
            "An image and services need a machine that runs steps in containers. Leave them out, or let the step ask for another kind.".into()
        }
        Kind::Command if doing.run.began_untrusted => {
            "This run is about content from outside that nobody accepted. Someone with write access can accept it. Then run all of it again.".into()
        }
        Kind::Command if doing.d.may.directly.iter().any(|k| k == kind) => return None,
        Kind::Command => format!("Add {kind} to may.directly, so that whoever turns this on sees it."),
        _ => "An agent needs a machine that runs steps in containers.".into(),
    })
}
pub(crate) fn may_directly(doing: &Doing, step: &Step) -> bool {
    not_directly(doing, step).is_none()
}

/// Which kind of machine a step should wait for and what its page says meanwhile, or why it need not wait.
pub(crate) fn wanted(
    v: &View,
    doing: &Doing,
    step: &Step,
    size: Size,
) -> Result<Result<(String, &'static str), String>, Fault> {
    let (place, kind) = (&doing.run.place, step.machines.as_deref().unwrap_or_default());
    let why_not = not_directly(doing, step);
    v.as_system("whether any machine can do a step", |v| {
        let all = here(v, place)?;
        let a = asks(kind, size, why_not.is_none());
        let is = |k: &str| {
            all.iter().any(|m| can_do(a, seen_by(m, kind)) && m.is.as_ref().is_some_and(|i| i.kind() == k))
        };
        Ok(match offer(a, all.iter().map(|m| seen_by(m, kind))) {
            // Whoever names nothing gets the same processor each time, and not whichever is free.
            Offer::Waits if !a.names && is(X86) && is(ARM) => Ok((X86.to_owned(), "Waiting for a machine.")),
            Offer::Waits => Ok((kind.to_owned(), "Waiting for a machine.")),
            Offer::WaitsForFirst => {
                Ok((String::new(), "Waiting for a machine, and none is attached here yet. Attach one under Machines."))
            }
            Offer::NoSuchKind => {
                let known: BTreeSet<String> = all.iter().flat_map(names).collect();
                let known: Vec<String> = known.into_iter().collect();
                let asked = if a.names { format!("No machine here is {kind}.") } else { "No machine here runs Linux.".into() };
                Err(if known.is_empty() {
                    format!("{asked} Attach one under Machines and start it, or let the step ask for another kind.")
                } else {
                    format!("{asked} There is {}. Attach one under Machines, or let the step ask for another kind.", known.join(", "))
                })
            }
            Offer::NotDirectly => Err(format!(
                "On {kind} here, commands run directly, and nothing shuts them in. This step may not. {}",
                why_not.unwrap_or_default()
            )),
            Offer::TooLarge => {
                let of_kind = all.iter().filter(|m| is_of_kind(a, seen_by(m, kind)));
                let largest = of_kind.filter_map(|m| m.is.as_ref()).max_by_key(|i| (i.processors, i.memory));
                let has = largest.map_or(String::new(), |i| {
                    format!(" The largest has {} processors and {} GB.", i.processors, i.memory.div_ceil(1024))
                });
                Err(format!(
                    "No machine here is large enough. The step needs {} processors and {} GB.{has} Attach a larger one, or let the step ask for a smaller size.",
                    a.processors,
                    size.holds().1
                ))
            }
        })
    })
}

/// A machine went, or turned out to be another. Steps that only it could have done need not wait any more.
/// Runs as the system.
pub(crate) fn changed(tx: &mut Tx, was: &Machine) -> Result<(), Fault> {
    let mut left = Vec::new();
    for kind in names(was).into_iter().chain([String::new()]) {
        if was.place == Scope::org() {
            left.extend(tx.by::<StepRun>("offered", &(&kind,), None, usize::MAX)?.items);
            continue;
        }
        for place in works_at(tx, &was.place)? {
            left.extend(tx.by::<StepRun>("offered_at", &(&kind, &place.0), None, usize::MAX)?.items);
        }
    }
    for s in left {
        let mut doing = Doing::load(tx, &s.run)?;
        let Some(i) = doing.find(s.at, s.item) else { continue };
        let step = doing.step(i)?;
        match wanted(tx, &doing, step, s.size.unwrap_or(step.size))? {
            Ok((kind, note)) => doing.wait_for(i, kind, note),
            Err(why) if s.state == StepState::Running => {
                let a = Attempt { run: s.run.clone(), at: s.at, item: s.item, attempt: s.attempt };
                crate::hands::gone(tx, &mut doing, i, &a, &why)?;
            }
            Err(why) => doing.refuse_offer(tx, i, &why)?,
        }
        doing.go(tx)?;
        doing.save(tx)?;
    }
    Ok(())
}
