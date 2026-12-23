//! Whether content may be relied on for actions with consequences (ACC-14), and who may be given a
//! secret (G14).

use crate::access::{Level, Role};

/// Why content is untrusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Untrusted {
    /// Its author cannot write to the place it is in.
    Author,
    /// A run wrote it after executing or reading untrusted content.
    Run,
    /// It came from a web page, or from an outside service or tool.
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Writing {
    /// What the author has at the place, after every limit on their authority.
    pub level: Level,
    pub role: Role,
    /// The organization chose to trust all its members.
    pub members_trusted: bool,
    /// The author is a run that has executed or read untrusted content.
    pub untrusted_run: bool,
    pub from_outside: bool,
}

/// Whether new content is untrusted, and why. Where several reasons apply, the one that no
/// setting can lift comes first.
pub fn origin(w: Writing) -> Option<Untrusted> {
    let insider = w.members_trusted && matches!(w.role, Role::Owner | Role::Admin | Role::Member);
    if w.untrusted_run {
        Some(Untrusted::Run)
    } else if w.from_outside {
        Some(Untrusted::Outside)
    } else if w.level < Level::Write && !insider {
        Some(Untrusted::Author)
    } else {
        None
    }
}

/// Content that replaces earlier content. Rewriting never makes untrusted content trusted: only
/// accepting it does.
pub fn rewritten(old: Option<Untrusted>, old_accepted: bool, new: Option<Untrusted>) -> Option<Untrusted> {
    match new {
        Some(_) => new,
        None if old_accepted => None,
        None => old,
    }
}

/// How content came to be accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accepting {
    /// Someone accepts it directly, or by approving the pull request that contains it.
    Someone { level: Level, in_person: bool },
    /// A policy for unattended merging does.
    Policy { allows_untrusted: bool, set_by_a_manager: bool },
}
pub fn may_accept(a: Accepting) -> bool {
    match a {
        Accepting::Someone { level, in_person } => level >= Level::Write && in_person,
        Accepting::Policy { allows_untrusted, set_by_a_manager } => allows_untrusted && set_by_a_manager,
    }
}

/// Whether a run is untrusted once it has read or executed something. It never goes back.
pub fn after_reading(untrusted_run: bool, source_is_untrusted: bool) -> bool {
    untrusted_run || source_is_untrusted
}

/// Whether a step may be given a secret (G14).
pub fn may_have_secret(step_names_it: bool, untrusted_run: bool) -> bool {
    step_names_it && !untrusted_run
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn level() -> Level {
        match kani::any::<u8>() % 4 {
            0 => Level::None,
            1 => Level::Read,
            2 => Level::Write,
            _ => Level::Manage,
        }
    }
    fn role() -> Role {
        match kani::any::<u8>() % 5 {
            0 => Role::Owner,
            1 => Role::Admin,
            2 => Role::Member,
            3 => Role::Guest,
            _ => Role::Outsider,
        }
    }
    fn why() -> Option<Untrusted> {
        match kani::any::<u8>() % 4 {
            0 => None,
            1 => Some(Untrusted::Author),
            2 => Some(Untrusted::Run),
            _ => Some(Untrusted::Outside),
        }
    }
    fn writing() -> Writing {
        Writing {
            level: level(),
            role: role(),
            members_trusted: kani::any(),
            untrusted_run: kani::any(),
            from_outside: kani::any(),
        }
    }

    /// ACC-14. All cases: what a tainted run or an outside service writes is never trusted, and
    /// neither is what someone without write access writes, unless members are trusted.
    #[kani::proof]
    fn trusted_content_comes_only_from_those_who_may_write() {
        let w = writing();
        if origin(w).is_none() {
            assert!(!w.untrusted_run && !w.from_outside);
            assert!(w.level >= Level::Write || w.members_trusted);
            assert!(w.level >= Level::Write || !matches!(w.role, Role::Guest | Role::Outsider));
        }
    }

    /// ACC-14. All cases: rewriting never makes unaccepted content trusted.
    #[kani::proof]
    fn rewriting_never_earns_trust() {
        let (old, new) = (why(), why());
        if rewritten(old, false, new).is_none() {
            assert!(old.is_none() && new.is_none());
        }
        assert!(new.is_none() || rewritten(old, kani::any(), new).is_some());
    }

    /// ACC-11, ACC-14. All cases: a program accepts nothing by itself.
    #[kani::proof]
    fn only_a_person_or_a_managers_policy_accepts() {
        let (level, in_person) = (level(), kani::any());
        assert!(may_accept(Accepting::Someone { level, in_person }) == (in_person && level >= Level::Write));
        let (allows_untrusted, set_by_a_manager) = (kani::any(), kani::any());
        if may_accept(Accepting::Policy { allows_untrusted, set_by_a_manager }) {
            assert!(allows_untrusted && set_by_a_manager);
        }
    }

    /// G14. Any sequence of up to 6 reads: once one is untrusted, no secret is given.
    #[kani::proof]
    #[kani::unwind(8)]
    fn no_secret_after_anything_untrusted() {
        let (mut untrusted, mut met_untrusted) = (false, false);
        for _ in 0..6 {
            let source = why();
            met_untrusted |= source.is_some();
            untrusted = after_reading(untrusted, source.is_some());
            let w = Writing { untrusted_run: untrusted, ..writing() };
            assert!(!met_untrusted || origin(w).is_some());
            assert!(!may_have_secret(kani::any(), untrusted) || !met_untrusted);
        }
        assert!(!may_have_secret(false, kani::any()));
    }
}
