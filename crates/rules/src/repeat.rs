//! The days on which something repeats (PLAN-13). Days are counted from 1970-01-01, a Thursday.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Every {
    Days(u32),
    /// `on` has bit 0 for Monday to bit 6 for Sunday.
    Weeks {
        every: u32,
        on: u8,
    },
    /// On the last day of a month that is shorter than `day`.
    Months {
        every: u32,
        day: u32,
    },
}

/// The first day of the rhythm that begins at `from` which is neither before it nor before `not_before`.
pub fn next(every: &Every, from: i64, not_before: i64) -> i64 {
    let least = from.max(not_before);
    match *every {
        Every::Days(n) => {
            let n = i64::from(n.max(1));
            from + (least - from + n - 1).div_euclid(n) * n
        }
        Every::Weeks { every, on } => {
            let monday = |day: i64| day - (day + 3).rem_euclid(7);
            let n = 7 * i64::from(every.max(1));
            let first = monday(from);
            // Weeks begin on Monday, so "every two weeks on Monday and Friday" keeps both in one week.
            let mut week = first + (monday(least) - first).div_euclid(n) * n;
            loop {
                for d in 0..7 {
                    if on & (1 << d) != 0 && week + d >= least {
                        return week + d;
                    }
                }
                if on & 0x7f == 0 {
                    return least;
                }
                week += n;
            }
        }
        Every::Months { every, day } => {
            let n = i64::from(every.max(1));
            let (y0, m0) = month(from);
            let start = y0 * 12 + m0 - 1;
            let (y, m) = month(least);
            let mut at = start + (y * 12 + m - 1 - start).div_euclid(n) * n;
            loop {
                let (y, m) = (at.div_euclid(12), at.rem_euclid(12) + 1);
                let d = first(y, m) + i64::from(day.clamp(1, 31)).min(length(y, m)) - 1;
                if d >= least {
                    return d;
                }
                at += n;
            }
        }
    }
}
/// The day number of the first of a month.
fn first(y: i64, m: i64) -> i64 {
    // Days before this year, and before this month in it.
    let before = 365 * (y - 1970) + (y - 1).div_euclid(4) - (y - 1).div_euclid(100) + (y - 1).div_euclid(400) - 477;
    before + (1..m).map(|m| length(y, m)).sum::<i64>()
}
fn length(y: i64, m: i64) -> i64 {
    match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
fn month(day: i64) -> (i64, i64) {
    let mut y = 1970 + day.div_euclid(366);
    while first(y + 1, 1) <= day {
        y += 1;
    }
    let mut m = 1;
    while m < 12 && first(y, m + 1) <= day {
        m += 1;
    }
    (y, m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn months_begin_where_they_do() {
        for (y, m, day) in [(1970, 1, 0), (1970, 3, 59), (1972, 3, 790), (2000, 3, 11_017), (2027, 1, 20_819)] {
            assert_eq!(first(y, m), day, "{y}-{m}");
            assert_eq!(month(day), (y, m));
            assert_ne!(month(day - 1), (y, m));
        }
    }
    #[test]
    fn a_short_month_uses_its_last_day() {
        // From 1970-01-31, every month.
        let every = Every::Months { every: 1, day: 31 };
        let mut day = 30;
        let mut all = vec![day];
        for _ in 0..3 {
            day = next(&every, 30, day + 1);
            all.push(day);
        }
        assert_eq!(all, [30, 58, 89, 119]);
    }
    fn every() -> impl Strategy<Value = Every> {
        prop_oneof![
            (1u32..40).prop_map(Every::Days),
            (1u32..6, 1u8..128).prop_map(|(every, on)| Every::Weeks { every, on }),
            (1u32..14, 1u32..32).prop_map(|(every, day)| Every::Months { every, day }),
        ]
    }
    /// The same rhythm, worked out by looking at one day after another.
    fn is_on(every: &Every, from: i64, day: i64) -> bool {
        match *every {
            Every::Days(n) => (day - from) % i64::from(n) == 0,
            Every::Weeks { every, on } => {
                let week = |d: i64| (d + 3).div_euclid(7);
                on & (1 << (day + 3).rem_euclid(7)) != 0 && (week(day) - week(from)) % i64::from(every) == 0
            }
            Every::Months { every, day: wanted } => {
                let ((y, m), (y0, m0)) = (month(day), month(from));
                (y * 12 + m - y0 * 12 - m0) % i64::from(every) == 0
                    && day - first(y, m) + 1 == i64::from(wanted).min(length(y, m))
            }
        }
    }
    proptest! {
        #[test]
        fn the_next_day_is_the_first_that_fits(every in every(), from in 0i64..40_000, later in -50i64..900) {
            let day = next(&every, from, from + later);
            let least = from.max(from + later);
            prop_assert!(day >= least && is_on(&every, from, day));
            prop_assert!((least..day).all(|d| !is_on(&every, from, d)));
        }
    }
}
