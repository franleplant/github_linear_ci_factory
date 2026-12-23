//! Calendar days, written `YYYY-MM-DD` and counted from 1970-01-01.

use kernel::Fault;

pub const DAY: u64 = 86_400_000;

/// The day with this number, by Howard Hinnant's `civil_from_days`.
pub fn text(day: i64) -> String {
    let (y, m, d) = civil(day);
    format!("{y:04}-{m:02}-{d:02}")
}
pub fn civil(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}
pub fn number(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
pub fn parse(s: &str) -> Result<i64, Fault> {
    let wrong = || Fault::invalid(format!("\"{s}\" is not a date. Write it like 2027-03-31."));
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' || !s.is_ascii() {
        return Err(wrong());
    }
    let part = |from: usize, to: usize| s[from..to].parse::<i64>().map_err(|_| wrong());
    let day = number(part(0, 4)?, part(5, 7)?, part(8, 10)?);
    if text(day) == s { Ok(day) } else { Err(wrong()) }
}
pub fn of(ms: u64) -> i64 {
    i64::try_from(ms / DAY).unwrap_or(i64::MAX / 2)
}
/// Midnight at the start of a day, in UTC.
pub fn start(day: i64) -> u64 {
    u64::try_from(day).unwrap_or(0).saturating_mul(DAY)
}

#[cfg(test)]
mod tests {
    #[test]
    fn days_and_dates_go_both_ways() {
        assert_eq!(super::text(0), "1970-01-01");
        for day in (-200_000..200_000).step_by(7) {
            assert_eq!(super::parse(&super::text(day)).ok(), Some(day).filter(|d| super::text(*d).len() == 10));
        }
        for wrong in ["2026-02-29", "2026-13-01", "2026-1-01", "yesterday", "2026-01-0a", "٣٣٣٣٣"] {
            assert!(super::parse(wrong).is_err(), "{wrong}");
        }
    }
}
