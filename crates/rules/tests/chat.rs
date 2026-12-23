//! Working hours with real times, which the proof leaves out.

use proptest::prelude::*;
use rules::chat::{DAY, Hours, MINUTE, deliver_at, is_quiet};

const NINE_TO_FIVE: Hours = Hours { days: 0b001_1111, from: 540, to: 1020, offset: -180 };

#[test]
fn a_friday_evening_waits_for_monday_morning() {
    // Friday 18 December 2026, 21:00 UTC, is 18:00 three hours west.
    let friday = 1_797_627_600_000;
    assert!(is_quiet(friday, Some(NINE_TO_FIVE), 0));
    // Monday 21 December 2026, 12:00 UTC, is 09:00 there.
    assert_eq!(deliver_at(friday, Some(NINE_TO_FIVE), 0), 1_797_854_400_000);
    assert!(!is_quiet(friday - 2 * 60 * MINUTE, Some(NINE_TO_FIVE), 0));
}

proptest! {
    #[test]
    fn what_is_held_back_arrives_at_the_first_minute_they_are_back(
        now in 0..4_000_000_000_000u64, days in 1..128u8, from in 0..1440u16, to in 0..1440u16,
        offset in -1439..1440i16, quiet_for in 0..3 * DAY,
    ) {
        let hours = Some(Hours { days, from, to, offset });
        let dnd = now + quiet_for;
        let at = deliver_at(now, hours, dnd);
        prop_assert!(at >= dnd && at <= dnd + 7 * DAY);
        prop_assert!(!is_quiet(at, hours, dnd));
        prop_assert!(at == dnd || is_quiet(at - 1, hours, dnd));
        // Nothing earlier would have done, at any quarter of an hour in between.
        let mut t = dnd;
        while t < at {
            prop_assert!(is_quiet(t, hours, dnd));
            t += 15 * MINUTE;
        }
    }
}
