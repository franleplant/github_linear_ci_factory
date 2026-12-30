//! Keys that services and model providers are reached with (FAC-2, FAC-19): when they end, who needs them, and
//! how one is replaced. The key before stays, sealed, until the new one was let in once. If the new one is
//! refused, the one before is used in the same moment, so that a wrong copy stops nobody.

use crate::definition::Definition;
use crate::ops::Agent;
use jiff::{Timestamp, civil::Date, fmt::strtime, tz::TimeZone};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What is known of a key. The key itself cannot be read back by anyone.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AboutKey {
    /// When it was entered.
    pub since: u64,
    /// When it ends, as the service says or as a person did. Nothing if nobody knows, or if it does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends: Option<u64>,
    /// It replaced another and was not let in yet. If it is refused, the one before is used again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub untried: bool,
    /// When a key that should have replaced this one was refused, so that this one is used again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<u64>,
}
/// The key before, for as long as the new one was not let in.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Before {
    pub sealed: String,
    pub about: AboutKey,
}
/// The same value sealed for the same place is always the same text, so `had` tells whether it is a new one.
pub(crate) fn replaces(
    now: u64,
    had: Option<Before>,
    before: Option<Before>,
    sealed: &str,
    ends: Option<u64>,
) -> (AboutKey, Option<Before>) {
    match (had, before) {
        (Some(h), before) if h.sealed == sealed => (AboutKey { refused: None, ..h.about }, before),
        // Someone went back by hand.
        (_, Some(b)) if b.sealed == sealed => (AboutKey { refused: None, ..b.about }, None),
        (had, before) => {
            let before = before.or(had);
            (AboutKey { since: now, ends, untried: before.is_some(), refused: None }, before)
        }
    }
}
/// What a person said of its end, with 0 for one that does not end.
pub(crate) fn end(now: u64, said: Option<u64>) -> Result<Option<Option<u64>>, Fault> {
    match said {
        None => Ok(None),
        Some(0) => Ok(Some(None)),
        Some(at) if at <= now => {
            Err(Fault::invalid("That is over already. Say when the key ends, or 0 if it does not."))
        }
        Some(at) => Ok(Some(Some(at))),
    }
}

/// How a request went, as far as it says something about the key.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum How {
    In,
    Refused,
    /// The key counts, but not for this.
    Lacks,
    Unsure,
}
/// Which key let us in, if that is certain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Went {
    New,
    Before,
    Neither,
}
/// Asks with the new key, and with the one before if that is refused. Whoever refuses does nothing else, so
/// asking twice does nothing twice.
pub(crate) fn either<T>(
    first: T,
    how: impl Fn(&T) -> How,
    with_before: impl FnOnce() -> Result<T, Fault>,
) -> Result<(T, Option<Went>), Fault> {
    let new = how(&first);
    if new == How::In {
        return Ok((first, Some(Went::New)));
    }
    if new == How::Unsure {
        return Ok((first, None));
    }
    let second = with_before()?;
    Ok(match (new, how(&second)) {
        (_, How::In) => (second, Some(Went::Before)),
        (How::Refused, How::Refused) => (first, Some(Went::Neither)),
        (How::Refused, _) => (second, None),
        _ => (first, None),
    })
}

/// The agents that need something, by what they are made of. Removed ones do not.
pub(crate) fn users(v: &View, needs: impl Fn(&Definition) -> Result<bool, Fault>) -> Result<Vec<String>, Fault> {
    let mut all = Vec::new();
    for a in v.list::<Agent>(&(), None, usize::MAX)?.items {
        if needs(&a.definition)? && v.get::<Member>(&a.id)?.is_some_and(|m| m.active) {
            all.push(a.id);
        }
    }
    Ok(all)
}

/// A time as services write the end of a key: `2027-03-01 14:50:20 UTC` at GitHub, `2027-03-01` at GitLab.
pub(crate) fn when(said: &str) -> Option<u64> {
    let said = said.trim();
    let full = said.strip_suffix("UTC").map_or_else(|| said.to_owned(), |s| format!("{s}+0000"));
    let at: Timestamp = match said.parse::<Date>() {
        Ok(d) if said.len() == 10 => d.to_zoned(TimeZone::UTC).ok()?.timestamp(),
        _ => strtime::parse("%Y-%m-%d %H:%M:%S %z", &full).ok()?.to_timestamp().ok()?,
    };
    u64::try_from(at.as_millisecond()).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn ends_are_read_as_services_write_them() {
        assert_eq!(when("2027-03-01"), Some(1_803_859_200_000));
        assert_eq!(when("2027-03-01 14:50:20 UTC"), Some(1_803_912_620_000));
        assert_eq!(when("2027-03-01 14:50:20 -0700"), Some(1_803_937_820_000));
        for no in ["", "never", "2027-13-01", "2027-03-01T"] {
            assert_eq!(when(no), None, "{no}");
        }
    }

    #[test]
    fn the_last_key_that_worked_stays_until_another_does() {
        let key = |sealed: &str| Some(Before { sealed: sealed.into(), about: AboutKey::default() });
        let kept = |had, before, new| {
            let (about, before) = replaces(9, had, before, new, None);
            (about.untried, before.map(|b| b.sealed))
        };
        assert_eq!(kept(None, None, "a"), (false, None));
        assert_eq!(kept(key("a"), None, "b"), (true, Some("a".into())));
        // Another new one before anyone was let in with `b`.
        assert_eq!(kept(key("b"), key("a"), "c"), (true, Some("a".into())));
        assert_eq!(kept(key("b"), key("a"), "a"), (false, None));
        assert_eq!(kept(key("a"), None, "a"), (false, None));
    }

    #[test]
    fn the_one_before_is_asked_only_if_the_new_one_is_refused() {
        use How::*;
        let went = |new: How, old: How| either(new, |h| *h, || Ok(old)).unwrap().1;
        for old in [In, Refused, Lacks, Unsure] {
            assert_eq!(went(In, old), Some(Went::New));
            assert_eq!(went(Unsure, old), None);
        }
        assert_eq!(went(Refused, In), Some(Went::Before));
        assert_eq!(went(Lacks, In), Some(Went::Before));
        assert_eq!(went(Refused, Refused), Some(Went::Neither));
        for (new, old) in [(Refused, Lacks), (Refused, Unsure), (Lacks, Refused), (Lacks, Lacks), (Lacks, Unsure)] {
            assert_eq!(went(new, old), None);
        }
    }
}
