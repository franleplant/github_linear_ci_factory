//! What is kept in a conversation, and when someone is left in peace (G12, CHAT-11, CHAT-13,
//! CHAT-15).

/// Milliseconds.
pub const MINUTE: u64 = 60_000;
pub const DAY: u64 = 1440 * MINUTE;

/// The number of the next message. Numbers have no gaps, so a reader who has 1 to `last` knows
/// that nothing is missing. `None` only after 2^64 messages.
pub fn next(last: u64) -> Option<u64> {
    last.checked_add(1)
}

/// How long messages stay when several settings apply, such as those of two organizations that
/// share a channel: the shortest. `None` is for ever.
pub fn shortest(settings: &[Option<u32>]) -> Option<u32> {
    let mut result = None;
    let mut i = 0;
    while i < settings.len() {
        result = match (result, settings[i]) {
            (Some(a), Some(b)) if b < a => Some(b),
            (None, b) => b,
            (a, _) => a,
        };
        i += 1;
    }
    result
}

/// Whether a message written at `at` is still there at `now`.
pub fn is_kept(at: u64, now: u64, days: Option<u32>) -> bool {
    match days {
        None => true,
        Some(d) => now.saturating_sub(at) < (d as u64).saturating_mul(DAY),
    }
}

/// When someone wants to hear from others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hours {
    /// One bit for each day of the week, Monday lowest.
    pub days: u8,
    /// Minutes after midnight. When `to` is not after `from`, the hours go past midnight and
    /// belong to the day they began.
    pub from: u16,
    pub to: u16,
    /// What to add to UTC, in minutes, to get their time.
    pub offset: i16,
}

const WEEK: u32 = 7 * 1440;

/// Minutes since the start of Monday where they are.
fn minute_of_week(now: u64, offset: i16) -> u32 {
    // 1 January 1970 was a Thursday, three days after a Monday. The extra week keeps it positive.
    let m = (now / MINUTE % WEEK as u64) as i64 + (3 + 7) * 1440 + offset as i64;
    (m % WEEK as i64) as u32
}

/// `minute` counts from the start of Monday.
fn at_work(minute: u32, h: &Hours) -> bool {
    let (day, m) = ((minute / 1440) % 7, minute % 1440);
    let on = |d: u32| h.days & (1 << d) != 0;
    let (from, to) = (h.from as u32, h.to as u32);
    if from < to { on(day) && from <= m && m < to } else { (on(day) && from <= m) || (on((day + 6) % 7) && m < to) }
}

/// How many minutes until they are at work. With no working day at all, a week, so that nothing
/// is held back for ever.
fn until_work(minute: u32, h: &Hours) -> u32 {
    if at_work(minute, h) {
        return 0;
    }
    // They are off, so the next time is when hours next begin.
    let (day, m, from) = (minute / 1440, minute % 1440, h.from as u32);
    let mut ahead = if m < from { 0 } else { 1 };
    while ahead < 7 && h.days & (1 << ((day + ahead) % 7)) == 0 {
        ahead += 1;
    }
    ahead * 1440 + from - m
}

/// Whether they should be left in peace now.
pub fn is_quiet(now: u64, hours: Option<Hours>, disturb_after: u64) -> bool {
    now < disturb_after || hours.is_some_and(|h| !at_work(minute_of_week(now, h.offset), &h))
}

/// The first time from `now` on at which they may be disturbed.
pub fn deliver_at(now: u64, hours: Option<Hours>, disturb_after: u64) -> u64 {
    let start = if now < disturb_after { disturb_after } else { now };
    let wait = hours.map_or(0, |h| until_work(minute_of_week(start, h.offset), &h));
    if wait == 0 { start } else { (start / MINUTE).saturating_add(wait as u64).saturating_mul(MINUTE) }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn hours() -> Hours {
        let h = Hours { days: kani::any(), from: kani::any(), to: kani::any(), offset: kani::any() };
        kani::assume(h.from < 1440 && h.to < 1440 && h.days < 128);
        h
    }

    /// G12. All cases: what a retention setting removes is always the oldest part, so what is
    /// left of a conversation has no holes.
    #[kani::proof]
    fn retention_never_removes_a_message_and_keeps_an_older_one() {
        let (older, newer, now, days): (u64, u64, u64, Option<u32>) =
            (kani::any(), kani::any(), kani::any(), kani::any());
        kani::assume(older <= newer);
        assert!(!is_kept(older, now, days) || is_kept(newer, now, days));
        assert!(days.is_some() || is_kept(older, now, days));
    }

    /// G12. All cases: a message that is gone stays gone, whatever time passes.
    #[kani::proof]
    fn what_retention_removed_does_not_come_back() {
        let (at, now, later, days): (u64, u64, u64, Option<u32>) = (kani::any(), kani::any(), kani::any(), kani::any());
        kani::assume(now <= later);
        assert!(is_kept(at, now, days) || !is_kept(at, later, days));
    }

    /// CHAT-13. Limits: up to 4 settings.
    #[kani::proof]
    #[kani::unwind(6)]
    fn the_shortest_setting_wins() {
        let all: [Option<u32>; 4] = kani::any();
        let n: usize = kani::any();
        kani::assume(n <= all.len());
        let result = shortest(&all[..n]);
        let i: usize = kani::any();
        kani::assume(i < n);
        if let Some(d) = all[i] {
            assert!(result.is_some_and(|r| r <= d));
        }
        // It is one of the settings, and not something shorter still.
        if let Some(r) = result {
            let mut found = false;
            for s in &all[..n] {
                found |= *s == Some(r);
            }
            assert!(found);
        }
    }

    /// CHAT-11. Every minute of the week and all hours. Turning a time into a minute of the week
    /// is tested and not proved.
    #[kani::proof]
    #[kani::unwind(9)]
    fn held_back_until_they_are_back_and_no_longer_than_a_week() {
        let (h, minute) = (hours(), kani::any());
        kani::assume(h.days != 0 && minute < WEEK);
        let wait = until_work(minute, &h);
        assert!(wait <= WEEK);
        assert!(at_work((minute + wait) % WEEK, &h));
        assert!((wait == 0) == at_work(minute, &h));
    }
}
