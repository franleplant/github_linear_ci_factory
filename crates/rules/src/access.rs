//! Who may do what (G8, G9).

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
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
#[cfg_attr(kani, derive(kani::Arbitrary))]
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
    // A guest reads or writes where invited, and manages nothing, also not through a team (ACC-13).
    let most = match role {
        Role::Outsider => Level::None,
        Role::Guest => Level::Write,
        _ => Level::Manage,
    };
    let granted = granted.min(most);
    by_visibility.max(by_role).max(granted)
}

/// Whether what someone was given can change what they have. Where it cannot, nobody has to look.
pub fn does_giving_count(role: Role, visibility: Visibility) -> bool {
    !matches!(
        (role, visibility),
        (Role::Outsider, _)
            | (Role::Owner | Role::Admin, Visibility::Public | Visibility::Organization | Visibility::Private)
    )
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

/// What someone has at one place: a level, and whether they belong there or only see it because
/// it is public. The difference decides who may read agent transcripts (ACC-13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub level: Level,
    pub inside: bool,
}

/// What an outsider has at their own copy of public code: enough to push to it and propose changes,
/// and nothing that uses what belongs to the organization, such as its runners and secrets.
pub fn own_copy(role: Role, visibility: Visibility) -> Option<Standing> {
    match (role, visibility) {
        (Role::Outsider, Visibility::Public) => Some(Standing { level: Level::Write, inside: false }),
        _ => None,
    }
}

/// What someone outside the organization has at a private place that they were let into, such as
/// their own report of a vulnerability (CODE-20): they read and answer there, as anyone does at a
/// public place, and nothing else.
pub fn let_in(role: Role, visibility: Visibility) -> Option<Standing> {
    match (role, visibility) {
        (Role::Outsider, Visibility::Private) => Some(Standing { level: Level::Read, inside: false }),
        _ => None,
    }
}

/// Whether a member belongs at a place, rather than reading it as anyone could.
pub fn is_inside(role: Role, visibility: Visibility, granted: Level) -> bool {
    match (role, visibility) {
        (Role::Outsider, _) => false,
        (Role::Owner | Role::Admin | Role::Member, Visibility::Public) => true,
        (Role::Guest, Visibility::Public) => granted > Level::None,
        _ => own_level(role, visibility, granted) > Level::None,
    }
}

/// The rows of the table in ACC-13.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    /// Code, pull requests, evidence, check results, and tickets not marked private.
    View,
    /// Also opening a ticket, and a pull request from a fork.
    Comment,
    ViewTranscript,
    /// Push to unprotected branches, claim and edit tickets.
    Edit,
    /// An approval that counts, and adding to the merge queue.
    Approve,
    StartWorkflow,
    /// One that names no one.
    AnswerDecision,
    AcceptUntrusted,
    ChangeWorkflow,
    ManageSecrets,
    /// Which workflows get a secret (CODE-18).
    AllowSecret,
    /// Open a terminal in a run, stop anyone's run.
    ControlRuns,
    /// Who may do what at a place, and what else its managers decide that is not a rule.
    ChangeAccess,
    /// Policy, critical markings and code owners: whatever lasts and can refuse or hold up what
    /// someone does. An agent can only propose it (FAC-28).
    ChangeRules,
    /// A flag on a run whose actions a person should look at (FAC-30).
    CloseFlag,
    /// A change to a pull request's own rules, a wider workflow, or a bypass the policy names.
    AcceptRuleChange,
}

/// The first thing that is missing for an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// They cannot see the place, and may not be told that it exists.
    Hidden,
    SignIn,
    /// They see it only because it is public.
    Invitation,
    Level(Level),
    /// A person has to confirm it with their own sign-in (ACC-11).
    Person,
}

pub fn needs(action: Action) -> Level {
    match action {
        Action::View | Action::Comment | Action::ViewTranscript => Level::Read,
        Action::Edit | Action::Approve | Action::StartWorkflow | Action::AnswerDecision | Action::AcceptUntrusted => {
            Level::Write
        }
        Action::ChangeWorkflow
        | Action::ManageSecrets
        | Action::AllowSecret
        | Action::ControlRuns
        | Action::ChangeAccess
        | Action::ChangeRules
        | Action::CloseFlag
        | Action::AcceptRuleChange => Level::Manage,
    }
}

pub fn needs_person(action: Action) -> bool {
    matches!(
        action,
        Action::AcceptUntrusted
            | Action::AllowSecret
            | Action::ChangeRules
            | Action::CloseFlag
            | Action::AcceptRuleChange
    )
}

/// The table in ACC-13. `in_person` is a person confirming with their own sign-in, never a token,
/// a connected client or an agent.
pub fn allowed(action: Action, has: Standing, signed_in: bool, in_person: bool) -> Result<(), Missing> {
    if has.level == Level::None {
        return Err(Missing::Hidden);
    }
    if action == Action::View {
        return Ok(());
    }
    if !signed_in {
        return Err(Missing::SignIn);
    }
    if has.level < needs(action) {
        return Err(Missing::Level(needs(action)));
    }
    if action != Action::Comment && !has.inside {
        return Err(Missing::Invitation);
    }
    if needs_person(action) && !in_person {
        return Err(Missing::Person);
    }
    Ok(())
}

/// Someone changing what someone else, or they themselves, may do at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Giving {
    /// What the giver has there now, after every limit on their authority.
    pub giver: Level,
    pub giver_is_agent: bool,
    /// The change is to the giver, a team they are in, or an agent they created.
    pub to_itself: bool,
    pub before: Level,
    pub after: Level,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotGiven {
    NeedsManage,
    AgentRaisingItself,
}

/// Only someone with the highest level gives any, so no one grants what they do not have. An agent can never raise itself (ACC-12).
pub fn may_give(g: Giving) -> Result<(), NotGiven> {
    if g.giver < Level::Manage {
        Err(NotGiven::NeedsManage)
    } else if g.giver_is_agent && g.to_itself && g.after > g.before {
        Err(NotGiven::AgentRaisingItself)
    } else {
        Ok(())
    }
}

/// Whether someone may be the reason that another has less at a place than before. An agent never
/// takes manage access from a person (ACC-13), or it could leave a place without anyone who can
/// correct it.
pub fn may_lower(giver_is_agent: bool, of_a_person: bool, before: Level, after: Level) -> bool {
    !(giver_is_agent && of_a_person && before == Level::Manage && after < Level::Manage)
}

pub fn rank(role: Role) -> u8 {
    match role {
        Role::Outsider => 0,
        Role::Guest => 1,
        Role::Member => 2,
        Role::Admin => 3,
        Role::Owner => 4,
    }
}

/// Whether someone with one role may change another's from `before` to `after`. `Outsider` stands
/// for not being in the organization, so this also covers adding and removing. Owners appoint
/// owners and administrators, and administrators control everyone below them (ACC-13).
pub fn may_set_role(giver: Role, giver_is_agent: bool, to_itself: bool, before: Role, after: Role) -> bool {
    let within = match giver {
        Role::Owner => true,
        Role::Admin => rank(before) < rank(Role::Admin) && rank(after) < rank(Role::Admin),
        _ => false,
    };
    within && !(giver_is_agent && to_itself && rank(after) > rank(before))
}

/// Someone changing who is accountable for an agent (ACC-5, ACC-12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sponsoring {
    pub giver_is_agent: bool,
    /// The agent is the giver, or one it created.
    pub to_itself: bool,
    /// The giver manages the organization's members.
    pub giver_manages_members: bool,
    /// The giver belongs to the organization and is not a guest.
    pub giver_is_member: bool,
    /// The giver is the sponsor now, or is in the team that is.
    pub giver_is_sponsor: bool,
    /// Nobody is accountable now, so the agent can do nothing.
    pub paused: bool,
    /// The new sponsor is the giver, or a team they are in.
    pub takes_it_on: bool,
}
pub fn may_change_sponsor(s: Sponsoring) -> bool {
    if s.giver_is_agent {
        // Never its own, nor one it created. For others, only what managing members allows.
        return !s.to_itself && s.giver_manages_members;
    }
    // Taking on an agent nobody answers for gives the taker nothing: it never has more than them.
    s.giver_manages_members || (s.giver_is_member && s.takes_it_on && (s.paused || s.giver_is_sponsor))
}

const DAY: u64 = 86_400_000;
/// How long before its end whoever answers for an access token hears of it at most, and how long after its end
/// they can still have it work again (ACC-6).
pub const ENDING: u64 = 7 * DAY;

/// From when on to say that an access token runs out: in the last tenth of its time, so that one made for a day
/// is not announced from the start.
pub fn ends_from(created: u64, until: u64) -> u64 {
    until - (until.saturating_sub(created) / 10).min(ENDING)
}
/// Whether to say so now. That goes on for a while after its end.
pub fn is_ending(created: u64, until: u64, now: u64) -> bool {
    now >= ends_from(created, until) && now < until.saturating_add(ENDING)
}

/// Until when an access token works if a person lets it work for `more` from now on. `maker` is the end of the
/// one it was made with. Nothing if that is no longer than it works anyway, or if it ended too long ago.
pub fn works_until(until: u64, maker: Option<u64>, more: u64, now: u64) -> Option<u64> {
    let then = now.saturating_add(more).min(maker.unwrap_or(u64::MAX));
    (then > until && then > now && now < until.saturating_add(ENDING)).then_some(then)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// ACC-6. All times.
    #[kani::proof]
    fn a_token_kept_longer_ends_with_the_one_it_was_made_with() {
        let (until, more, now): (u64, u64, u64) = (kani::any(), kani::any(), kani::any());
        let maker: Option<u64> = kani::any();
        if let Some(then) = works_until(until, maker, more, now) {
            assert!(then > until && then > now);
            assert!(maker.is_none_or(|m| then <= m));
            assert!(then - now <= more);
            assert!(now < until || now - until < ENDING);
        }
    }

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

    /// ACC-13. All cases.
    #[kani::proof]
    fn where_giving_does_not_count_it_changes_nothing() {
        let (role, visibility, granted) = (role(), visibility(), level());
        if !does_giving_count(role, visibility) {
            assert_eq!(own_level(role, visibility, granted), own_level(role, visibility, Level::None));
            assert_eq!(is_inside(role, visibility, granted), is_inside(role, visibility, Level::None));
        }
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

    /// G8, CODE-7. All cases.
    #[kani::proof]
    fn an_outsiders_copy_allows_no_more_than_public_things_do() {
        let (role, visibility, action) = (role(), visibility(), action());
        let Some(has) = own_copy(role, visibility) else { return };
        assert!(role == Role::Outsider && visibility == Visibility::Public);
        let anyone = Standing { level: Level::Read, inside: false };
        let person: bool = kani::any();
        assert!(allowed(action, has, true, person).is_ok() == allowed(action, anyone, true, person).is_ok());
    }

    /// G8, CODE-20. All cases: whoever was let in from outside can do there what they can at a public
    /// place, and nobody is let into a sealed one.
    #[kani::proof]
    fn someone_let_in_from_outside_reads_and_answers_and_no_more() {
        let (role, visibility, action) = (role(), visibility(), action());
        let Some(has) = let_in(role, visibility) else { return };
        assert!(role == Role::Outsider && visibility == Visibility::Private);
        let ok = allowed(action, has, kani::any(), kani::any()).is_ok();
        assert!(!ok || matches!(action, Action::View | Action::Comment));
    }

    /// ACC-3 and ACC-13. All cases.
    #[kani::proof]
    fn a_guest_sees_only_public_things_and_invitations() {
        let (visibility, granted) = (visibility(), level());
        let result = own_level(Role::Guest, visibility, granted);
        assert!(visibility == Visibility::Public || result == granted.min(Level::Write));
        assert!(result < Level::Manage);
    }

    fn action() -> Action {
        match kani::any::<u8>() % 16 {
            0 => Action::View,
            1 => Action::Comment,
            2 => Action::ViewTranscript,
            3 => Action::Edit,
            4 => Action::Approve,
            5 => Action::StartWorkflow,
            6 => Action::AnswerDecision,
            7 => Action::AcceptUntrusted,
            8 => Action::ChangeWorkflow,
            9 => Action::ManageSecrets,
            10 => Action::ControlRuns,
            11 => Action::ChangeAccess,
            12 => Action::ChangeRules,
            13 => Action::CloseFlag,
            14 => Action::AllowSecret,
            _ => Action::AcceptRuleChange,
        }
    }

    /// G8, ACC-13. All cases: nothing at all is allowed where someone has no access.
    #[kani::proof]
    fn a_hidden_place_allows_nothing() {
        let has = Standing { level: Level::None, inside: kani::any() };
        assert!(allowed(action(), has, kani::any(), kani::any()) == Err(Missing::Hidden));
    }

    /// ACC-11. All cases: without a person confirming, nothing reserved for a person happens.
    #[kani::proof]
    fn only_a_person_does_what_needs_a_person() {
        let (action, has) = (action(), Standing { level: level(), inside: kani::any() });
        if allowed(action, has, kani::any(), false).is_ok() {
            assert!(!needs_person(action));
        }
    }

    /// ACC-13. All cases: more access never takes an ability away.
    #[kani::proof]
    fn each_level_includes_the_ones_below() {
        let (action, signed_in, person) = (action(), kani::any(), kani::any());
        let (low, high) = (level(), level());
        kani::assume(low <= high);
        let inside: bool = kani::any();
        if allowed(action, Standing { level: low, inside }, signed_in, person).is_ok() {
            assert!(allowed(action, Standing { level: high, inside }, signed_in, person).is_ok());
            assert!(allowed(action, Standing { level: high, inside: true }, signed_in, person).is_ok());
        }
    }

    /// ACC-13. All cases: an outsider can view and comment on public things and nothing else, and
    /// someone not signed in can only view.
    #[kani::proof]
    fn an_outsider_views_and_comments_and_no_more() {
        let (visibility, granted, action) = (visibility(), level(), action());
        let has = Standing {
            level: own_level(Role::Outsider, visibility, granted),
            inside: is_inside(Role::Outsider, visibility, granted),
        };
        let signed_in = kani::any();
        let ok = allowed(action, has, signed_in, kani::any()).is_ok();
        let public = visibility == Visibility::Public;
        assert!(ok == (public && (action == Action::View || (action == Action::Comment && signed_in))));
    }

    /// Being inside always means having access. All cases.
    #[kani::proof]
    fn whoever_is_inside_can_read() {
        let (role, visibility, granted) = (role(), visibility(), level());
        assert!(!is_inside(role, visibility, granted) || own_level(role, visibility, granted) >= Level::Read);
    }

    /// ACC-12. All cases.
    #[kani::proof]
    fn no_one_gives_what_they_do_not_have_and_no_agent_raises_itself() {
        let g = Giving {
            giver: level(),
            giver_is_agent: kani::any(),
            to_itself: kani::any(),
            before: level(),
            after: level(),
        };
        if may_give(g).is_ok() {
            assert!(g.giver == Level::Manage && g.after <= g.giver);
            assert!(!(g.giver_is_agent && g.to_itself) || g.after <= g.before);
        }
    }

    /// ACC-13. All cases: whatever agents do, a person who manages a place still does.
    #[kani::proof]
    fn no_agent_takes_manage_access_from_a_person() {
        let (before, after) = (level(), level());
        if may_lower(true, true, before, after) && before == Level::Manage {
            assert!(after == Level::Manage);
        }
        assert!(may_lower(false, kani::any(), before, after));
    }

    /// ACC-12, ACC-13. All cases.
    #[kani::proof]
    fn only_owners_touch_owners_and_administrators() {
        let (giver, before, after) = (role(), role(), role());
        let (agent, itself): (bool, bool) = (kani::any(), kani::any());
        if may_set_role(giver, agent, itself, before, after) {
            assert!(rank(giver) >= rank(Role::Admin));
            assert!(rank(after) <= rank(giver));
            assert!(giver == Role::Owner || (rank(before) < rank(giver) && rank(after) < rank(giver)));
            assert!(!(agent && itself) || rank(after) <= rank(before));
        }
    }

    /// ACC-12, ACC-5. All cases: no agent changes its own sponsor, and nobody loses an agent they
    /// answer for except to those who manage members.
    #[kani::proof]
    fn no_agent_changes_its_own_sponsor() {
        let s = Sponsoring {
            giver_is_agent: kani::any(),
            to_itself: kani::any(),
            giver_manages_members: kani::any(),
            giver_is_member: kani::any(),
            giver_is_sponsor: kani::any(),
            paused: kani::any(),
            takes_it_on: kani::any(),
        };
        if may_change_sponsor(s) {
            assert!(!(s.giver_is_agent && s.to_itself));
            assert!(s.giver_manages_members || s.paused || s.giver_is_sponsor);
            assert!(s.giver_manages_members || s.takes_it_on);
        }
    }
}
