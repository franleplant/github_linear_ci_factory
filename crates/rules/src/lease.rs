//! A time-limited, exclusive hold (G3, TKT-11, TKT-12).
//!
//! `epoch` counts how many times the ticket has been held. A holder proves they still hold it by
//! quoting the epoch they were given, so someone who held it, lost it and wakes up later is
//! refused even if the same member holds it again.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lease<H> {
    pub holder: H,
    pub epoch: u64,
    /// The first millisecond at which the hold is no longer valid. `u64::MAX` never expires.
    pub until: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaseError {
    /// Someone else has it.
    Held,
    /// The caller does not hold it, or held it and no longer does.
    NotHolder,
    /// The hold ran out.
    Expired,
}

pub fn is_valid<H>(lease: &Option<Lease<H>>, now: u64) -> bool {
    matches!(lease, Some(l) if now < l.until)
}

/// Takes the hold if nobody has it. `last_epoch` is the highest epoch ever given out.
pub fn claim<H>(
    current: &Option<Lease<H>>,
    last_epoch: u64,
    holder: H,
    now: u64,
    duration: u64,
) -> Result<Lease<H>, LeaseError> {
    if is_valid(current, now) {
        return Err(LeaseError::Held);
    }
    Ok(Lease { holder, epoch: last_epoch.saturating_add(1), until: now.saturating_add(duration) })
}

/// Checks that the caller still has the hold they were given.
pub fn check<H: PartialEq>(current: &Option<Lease<H>>, holder: &H, epoch: u64, now: u64) -> Result<(), LeaseError> {
    match current {
        Some(l) if l.epoch == epoch && l.holder == *holder => {
            if now < l.until {
                Ok(())
            } else {
                Err(LeaseError::Expired)
            }
        }
        _ => Err(LeaseError::NotHolder),
    }
}

/// Extends the hold. Never shortens it, and never revives one that ran out.
pub fn renew<H: PartialEq + Clone>(
    current: &Option<Lease<H>>,
    holder: &H,
    epoch: u64,
    now: u64,
    duration: u64,
) -> Result<Lease<H>, LeaseError> {
    check(current, holder, epoch, now)?;
    match current {
        Some(l) => {
            Ok(Lease { holder: l.holder.clone(), epoch: l.epoch, until: l.until.max(now.saturating_add(duration)) })
        }
        None => Err(LeaseError::NotHolder),
    }
}

/// Gives the hold to someone else, whoever has it. Needs manage access, which the caller checks.
pub fn take_over<H>(last_epoch: u64, holder: H, now: u64, duration: u64) -> Lease<H> {
    Lease { holder, epoch: last_epoch.saturating_add(1), until: now.saturating_add(duration) }
}

/// Whether someone may push to the branch that the work is done on (TKT-23). A push cannot quote an
/// epoch, so it goes by the member. `last` is who held it until the hold ended: they have to claim
/// it again, because someone else may be about to.
pub fn may_push<H: PartialEq>(
    current: &Option<Lease<H>>,
    last: Option<&H>,
    who: &H,
    now: u64,
) -> Result<(), LeaseError> {
    match current {
        Some(l) if now < l.until => {
            if l.holder == *who {
                Ok(())
            } else {
                Err(LeaseError::Held)
            }
        }
        Some(l) if l.holder == *who => Err(LeaseError::Expired),
        _ if last == Some(who) => Err(LeaseError::Expired),
        _ => Ok(()),
    }
}

/// Stops the clock while the work waits only on others (TKT-24). A hold that ran out stays over.
pub fn stop<H>(lease: Lease<H>, now: u64) -> Result<Lease<H>, LeaseError> {
    if now < lease.until { Ok(Lease { until: u64::MAX, ..lease }) } else { Err(LeaseError::Expired) }
}

/// Starts a stopped clock again, at full length. One that is running is left alone.
pub fn restart<H>(lease: Lease<H>, now: u64, duration: u64) -> Lease<H> {
    if lease.until == u64::MAX { Lease { until: now.saturating_add(duration), ..lease } } else { lease }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn any_lease() -> Option<Lease<u8>> {
        if kani::any() { Some(Lease { holder: kani::any(), epoch: kani::any(), until: kani::any() }) } else { None }
    }

    /// G3. All cases of one step: a claim never displaces a valid hold.
    #[kani::proof]
    fn a_claim_never_displaces_a_valid_hold() {
        let (current, now) = (any_lease(), kani::any());
        let result = claim(&current, kani::any(), kani::any(), now, kani::any());
        assert!(result.is_err() == is_valid(&current, now));
    }

    /// G3. All cases of one step: once a later claim succeeds, the earlier holder is shut out at
    /// every time, even when the same member claimed again.
    #[kani::proof]
    fn a_later_claim_shuts_out_the_earlier_one() {
        let old: Lease<u8> = Lease { holder: kani::any(), epoch: kani::any(), until: kani::any() };
        let last: u64 = kani::any();
        kani::assume(old.epoch <= last && last < u64::MAX);
        if let Ok(new) = claim(&Some(old), last, kani::any(), kani::any(), kani::any()) {
            assert!(check(&Some(new), &old.holder, old.epoch, kani::any()).is_err());
        }
    }

    /// G3. All cases of one step.
    #[kani::proof]
    fn renewing_keeps_the_holder_and_never_shortens() {
        let (current, holder, epoch, now) = (any_lease(), kani::any(), kani::any(), kani::any());
        if let Ok(new) = renew(&current, &holder, epoch, now, kani::any()) {
            let Some(old) = current else { panic!() };
            assert!(now < old.until);
            assert!(new.holder == old.holder && new.epoch == old.epoch && new.until >= old.until);
        }
    }

    /// G3. All cases of one step: whoever had it before is shut out, at every time.
    #[kani::proof]
    fn taking_over_shuts_out_the_earlier_holder() {
        let old: Lease<u8> = Lease { holder: kani::any(), epoch: kani::any(), until: kani::any() };
        let last: u64 = kani::any();
        kani::assume(old.epoch <= last && last < u64::MAX);
        let new = take_over(last, kani::any(), kani::any(), kani::any());
        assert!(check(&Some(new), &old.holder, old.epoch, kani::any()).is_err());
    }

    /// G3 and TKT-23. All cases: while someone holds the work only they can push, and once a hold
    /// has ended whoever had it cannot, unless they hold it again.
    #[kani::proof]
    fn only_the_holder_pushes_and_never_after_their_hold_ended() {
        let (current, who, now) = (any_lease(), kani::any(), kani::any());
        let last: Option<u8> = if kani::any() { Some(kani::any()) } else { None };
        let may = may_push(&current, last.as_ref(), &who, now).is_ok();
        let had = last == Some(who) || matches!(current, Some(l) if l.holder == who);
        match current {
            Some(l) if is_valid(&current, now) => assert!(may == (l.holder == who)),
            _ => assert!(may == !had),
        }
    }

    /// TKT-24. All cases: stopping and starting the clock never moves the hold to anyone, never
    /// brings back one that ran out, and gives the full length again.
    #[kani::proof]
    fn a_stopped_clock_starts_again_at_full_length() {
        let old: Lease<u8> = Lease { holder: kani::any(), epoch: kani::any(), until: kani::any() };
        let (now, later, length): (u64, u64, u64) = (kani::any(), kani::any(), kani::any());
        kani::assume(later >= now);
        match stop(old, now) {
            Err(_) => assert!(!is_valid(&Some(old), now)),
            Ok(stopped) => {
                assert!(is_valid(&Some(old), now));
                let new = restart(stopped, later, length);
                assert!(new.holder == old.holder && new.epoch == old.epoch);
                assert!(new.until == later.saturating_add(length));
            }
        }
    }
}
