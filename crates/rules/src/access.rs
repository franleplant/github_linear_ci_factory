//! Who may do what (G8, G9).

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    None,
    Read,
    Write,
    Manage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Owner,
    Admin,
    Member,
    Guest,
    /// Not in the organization, or no longer active in it.
    Outsider,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    /// Readable by anyone, member or not.
    Public,
    /// Readable by members of the organization, but not by guests.
    Organization,
    /// Readable by invitation. Owners and administrators can manage it.
    Private,
    /// Readable by invitation, with no exception for administrators: private channels, direct
    /// messages, personal inboxes.
    Sealed,
}

/// What a member may do from their own standing. `granted` is the highest level they were given
/// directly or through a team.
pub fn own_level(role: Role, visibility: Visibility, granted: Level) -> Level {
    let by_visibility = match (visibility, role) {
        (Visibility::Public, _) => Level::Read,
        (Visibility::Organization, Role::Owner | Role::Admin | Role::Member) => Level::Read,
        _ => Level::None,
    };
    let by_role = match (role, visibility) {
        (Role::Owner | Role::Admin, v) if v != Visibility::Sealed => Level::Manage,
        _ => Level::None,
    };
    let granted = if role == Role::Outsider { Level::None } else { granted };
    by_visibility.max(by_role).max(granted)
}

/// Authority only narrows as it is passed on. An agent, a token, a workflow and the person who
/// asked each contribute a limit, and the result is never above any of them.
pub fn narrowed(own: Level, limits: &[Level]) -> Level {
    let mut level = own;
    let mut i = 0;
    while i < limits.len() {
        level = level.min(limits[i]);
        i += 1;
    }
    level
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
    fn visibility() -> Visibility {
        match kani::any::<u8>() % 4 {
            0 => Visibility::Public,
            1 => Visibility::Organization,
            2 => Visibility::Private,
            _ => Visibility::Sealed,
        }
    }

    /// G9. Limits: up to 4 limits, which is as many as one request carries.
    #[kani::proof]
    #[kani::unwind(6)]
    fn narrowing_never_exceeds_any_limit() {
        let own = level();
        let all = [level(), level(), level(), level()];
        let n: usize = kani::any();
        kani::assume(n <= all.len());
        let result = narrowed(own, &all[..n]);
        assert!(result <= own);
        let i: usize = kani::any();
        kani::assume(i < n);
        assert!(result <= all[i]);
    }

    /// G8. All cases.
    #[kani::proof]
    fn only_an_invitation_opens_what_is_sealed() {
        let (role, granted) = (role(), level());
        let result = own_level(role, Visibility::Sealed, granted);
        assert!(result <= granted);
    }

    /// G8. All cases.
    #[kani::proof]
    fn an_outsider_reads_public_things_and_no_more() {
        let (visibility, granted) = (visibility(), level());
        let result = own_level(Role::Outsider, visibility, granted);
        assert!(result <= Level::Read);
        assert!((result == Level::Read) == (visibility == Visibility::Public));
    }

    /// ACC-3. All cases.
    #[kani::proof]
    fn a_guest_sees_only_public_things_and_invitations() {
        let (visibility, granted) = (visibility(), level());
        let result = own_level(Role::Guest, visibility, granted);
        assert!(visibility == Visibility::Public || result == granted);
    }
}
