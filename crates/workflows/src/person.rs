//! What only a person signed in themselves may do to a workflow outside a pull request, whatever
//! access a token or an agent has (ACC-13, CODE-18).

use crate::definition::Definition;
use crate::in_code::has_secret;
use crate::secrets::Secret;
use kernel::op::RefusalCode;
use kernel::{Action, Fault, Scope, Tx, View};

/// Whether a branch requires a check of this name from a workflow: in this repository, or in any
/// if none is given. `crates/app` fills it in, because areas do not depend on each other.
#[derive(Clone, Copy)]
pub struct Required(pub fn(&View, Option<&str>, &str) -> Result<bool, Fault>);

/// Says which part of a change needs a person, where the general words would not.
pub(crate) fn allow(tx: &Tx, action: Action, place: &Scope, why: &str) -> Result<(), Fault> {
    match tx.allow(action, place) {
        Err(Fault::Refused(r)) if r.code == RefusalCode::NeedsPerson => {
            Err(Fault::refuse(RefusalCode::NeedsPerson, why))
        }
        other => other,
    }
}

/// Letting a workflow use a secret, or changing a step that is given one. `before` is what is in
/// force, if anything is.
pub(crate) fn may_use_secrets(
    tx: &Tx,
    place: &Scope,
    before: Option<&Definition>,
    after: &Definition,
) -> Result<(), Fault> {
    let had = |s: &String| before.is_some_and(|b| b.may.secrets.contains(s));
    if let Some(s) = after.may.secrets.iter().find(|s| !had(s)) {
        let why = format!(
            "This lets the workflow use the secret {s}, which a person who manages {} has to do. Ask one to save it and turn it on, signed in themselves.",
            place.0
        );
        return allow(tx, Action::AllowSecret, place, &why);
    }
    let proved = |s: &String| before.is_some_and(|b| b.may.prove.contains(s));
    if let Some(s) = after.may.prove.iter().find(|s| !proved(s)) {
        let why = format!(
            "With this, {s} can let the workflow in without a key, so a person who manages {} has to allow it. Ask one to save it and turn it on, signed in themselves.",
            place.0
        );
        return allow(tx, Action::AllowSecret, place, &why);
    }
    let ran = |k: &String| before.is_some_and(|b| b.may.directly.contains(k));
    if let Some(k) = after.may.directly.iter().find(|k| !ran(k)) {
        let why = format!(
            "With this, commands of the workflow run directly on {k} machines, where nothing shuts them in, so a person who manages {} has to allow it. Ask one to save it and turn it on, signed in themselves.",
            place.0
        );
        return allow(tx, Action::AllowSecret, place, &why);
    }
    let same = |id: &str| before.and_then(|b| b.step(id));
    match after.steps.iter().find(|s| has_secret(s) && same(&s.id) != Some(s)) {
        None => Ok(()),
        Some(s) => {
            let why = format!(
                "The step {} is given a secret, so a person who manages {} has to change it, signed in themselves.",
                s.title(),
                place.0
            );
            allow(tx, Action::AllowSecret, place, &why)
        }
    }
}

/// Giving out a secret that is there already to more branches or places than before.
pub(crate) fn may_open(tx: &Tx, old: &Secret, new: &Secret) -> Result<(), Fault> {
    let wider = opens(&old.branches, &new.branches) || opens(&old.only_for, &new.only_for);
    if !wider {
        return Ok(());
    }
    let why = "More workflows could use this secret than before, so a person has to change its limits, signed in themselves. You can set a new value with the limits it has.";
    allow(tx, Action::AllowSecret, &new.place, why)
}
/// None listed means all.
fn opens<T: PartialEq>(old: &[T], new: &[T]) -> bool {
    !old.is_empty() && (new.is_empty() || new.iter().any(|n| !old.contains(n)))
}

/// Bringing into force, pausing or removing a workflow whose result a branch requires, outside a
/// pull request. `texts` is what was in force and what will be, so that nobody takes a check away and
/// nobody makes one that always passes.
pub(crate) fn may_change(tx: &Tx, place: &Scope, texts: &[&Definition]) -> Result<(), Fault> {
    let Ok(required) = tx.service::<Required>() else { return Ok(()) };
    // One of a team or the organization can be started about any repository.
    let repo = place.0.strip_prefix("repo:");
    let v: &View = tx;
    for name in texts.iter().flat_map(|d| &d.steps).filter_map(|s| s.check.as_deref()) {
        // Someone may manage a workflow of a team and not see the rules of every repository.
        if v.as_system("only whether a branch requires it", |v| (required.0)(v, repo, name))? {
            let why = format!(
                "A branch requires the check {name}, which this workflow makes. A person who manages {} has to change it, signed in themselves.",
                place.0
            );
            return allow(tx, Action::ChangeRules, place, &why);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::opens;

    #[test]
    fn limits_open_when_they_go_or_gain_an_entry() {
        assert!(!opens(&[], &["main"]));
        assert!(!opens(&["main", "next"], &["main"]));
        assert!(!opens::<&str>(&[], &[]));
        assert!(opens(&["main"], &[]));
        assert!(opens(&["main"], &["main", "next"]));
        assert!(opens(&["main"], &["next"]));
    }
}
