//! Who is told of what happened, by which route, and what stays in an inbox (NAV-3, NAV-4, NAV-11).

/// What something is to whoever is told of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A decision only they, or a few, can make.
    Decision,
    /// Something else they were asked to do.
    Request,
    /// Someone wrote to them.
    Mention,
    /// Something of theirs went wrong, or was finished.
    Outcome,
    /// Something happened to what they follow.
    News,
}
impl Kind {
    /// Meant for exactly them, and not for everyone who follows it.
    pub fn is_for_them(self) -> bool {
        matches!(self, Kind::Decision | Kind::Request | Kind::Mention)
    }
}

/// Who caused it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Person,
    /// An agent, or a program acting for someone.
    Agent,
    /// Plumbline itself: a check, a timer, a workflow.
    Plumbline,
}

/// What someone chose about one object, or about what it is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Following {
    On,
    /// Not followed, and taking part does not change that.
    Off,
    /// Only what is meant for exactly them.
    Muted,
}

/// Whether someone hears of it at all. `own` is what they did themselves.
pub fn is_told(own: bool, kind: Kind, following: Option<Following>) -> bool {
    !own && match kind {
        Kind::Decision | Kind::Request | Kind::Mention => true,
        Kind::Outcome => following != Some(Following::Muted),
        Kind::News => following == Some(Following::On),
    }
}

/// Where someone hears of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Routes {
    pub app: bool,
    pub browser: bool,
    pub email: bool,
    pub summary: bool,
}
impl Routes {
    /// Whether everything that arrives by `self` arrives as soon by `other`.
    pub fn is_within(self, other: Routes) -> bool {
        (!self.app || other.app)
            && (!self.browser || other.browser)
            && (!self.email || other.email)
            && (!self.summary || other.summary || other.email)
    }
}

/// For whoever has chosen nothing. Requests from people and decisions come first, and what
/// programs do comes last (NAV-4).
pub fn default_routes(kind: Kind, source: Source) -> Routes {
    let (app, browser, email, summary) = match (kind, source) {
        (Kind::Decision, _) | (Kind::Request | Kind::Mention, Source::Person) => (true, true, true, false),
        (Kind::Request | Kind::Mention, Source::Agent) => (true, true, false, true),
        (Kind::Request | Kind::Mention, Source::Plumbline) | (Kind::Outcome, _) => (true, false, false, true),
        (Kind::News, Source::Person) => (true, false, false, true),
        (Kind::News, Source::Agent | Source::Plumbline) => (false, false, false, true),
    };
    Routes { app, browser, email, summary }
}

/// Whether one line of an item is still open after everything up to a position of the log was
/// cleared. What came later was not seen, so it stays.
pub fn stays(open: bool, at: u64, cleared_up_to: u64) -> bool {
    open && at > cleared_up_to
}

/// Until when an item that was put off stays away, once something new was added to it. News
/// waits with it. What is meant for them, or is about something of theirs, does not.
pub fn put_off_after(until: Option<u64>, new: Kind) -> Option<u64> {
    if new == Kind::News { until } else { None }
}

/// Whether an item is in front of someone now.
pub fn is_shown(any_open: bool, put_off: Option<u64>, now: u64) -> bool {
    any_open && put_off.is_none_or(|until| until <= now)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn any_kind() -> Kind {
        match kani::any::<u8>() % 5 {
            0 => Kind::Decision,
            1 => Kind::Request,
            2 => Kind::Mention,
            3 => Kind::Outcome,
            _ => Kind::News,
        }
    }
    fn any_following() -> Option<Following> {
        match kani::any::<u8>() % 4 {
            0 => None,
            1 => Some(Following::On),
            2 => Some(Following::Off),
            _ => Some(Following::Muted),
        }
    }

    /// NAV-11. All cases: nobody hears of what they did, muting leaves only what is meant for
    /// them, and nothing but following brings news.
    #[kani::proof]
    fn muting_leaves_only_what_is_meant_for_them() {
        let (own, kind, f) = (kani::any(), any_kind(), any_following());
        let told = is_told(own, kind, f);
        assert!(!(own && told));
        if !own && kind.is_for_them() {
            assert!(told);
        }
        if told && f == Some(Following::Muted) {
            assert!(kind.is_for_them());
        }
        if told && kind == Kind::News {
            assert!(f == Some(Following::On));
        }
    }

    /// NAV-4. All cases: to begin with, nothing from a program reaches someone by a route by which
    /// the same from a person would not, and a decision reaches them by at least every other route.
    #[kani::proof]
    fn people_and_decisions_come_first() {
        let kind = any_kind();
        let [person, agent, plumbline] =
            [Source::Person, Source::Agent, Source::Plumbline].map(|s| default_routes(kind, s));
        assert!(agent.is_within(person) && plumbline.is_within(agent));
        for s in [Source::Person, Source::Agent, Source::Plumbline] {
            assert!(default_routes(kind, s).is_within(default_routes(Kind::Decision, s)));
        }
        // What is meant for someone, or is about something of theirs, is never only in the summary.
        assert!(kind == Kind::News || (person.app && agent.app && plumbline.app));
    }

    /// NAV-3. All cases: clearing never takes away what came after what was seen, never opens
    /// anything again, and takes away all that was seen.
    #[kani::proof]
    fn clearing_leaves_what_was_not_seen() {
        let (open, at, seen): (bool, u64, u64) = (kani::any(), kani::any(), kani::any());
        let after = stays(open, at, seen);
        assert!(!after || open);
        assert!(at <= seen || after == open);
        assert!(at > seen || !after);
    }

    /// NAV-3. All cases: what was put off comes back at its time by itself, and sooner when
    /// something other than news arrives.
    #[kani::proof]
    fn what_was_put_off_comes_back() {
        let (until, now): (u64, u64) = (kani::any(), kani::any());
        let kind = any_kind();
        assert!(is_shown(true, Some(until), now) == (now >= until));
        assert!(!is_shown(false, kani::any::<bool>().then_some(until), now));
        assert!(is_shown(true, put_off_after(Some(until), kind), now) == (kind != Kind::News || now >= until));
    }
}
