//! When a schedule is due (WF-2). Five fields in the order that people know from cron, read by the
//! clock on the wall in a time zone. Works out times and never asks what time it is.

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use jiff::tz::{AmbiguousOffset, TimeZone};

#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    minutes: Vec<i8>,
    hours: Vec<i8>,
    days: Vec<i8>,
    months: Vec<i8>,
    /// From 0, which is Sunday.
    weekdays: Vec<i8>,
    /// With both days given, either is enough, as everywhere else.
    either_day: bool,
    /// Every hour of the day, so that no hour is left out or added when the clock changes.
    every_hour: bool,
    zone: TimeZone,
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const WEEKDAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

/// Reads one field such as `*`, `5`, `1-5`, `*/15` or `mon,wed`.
fn field(text: &str, what: &str, from: i8, to: i8, names: &[&str]) -> Result<Vec<i8>, String> {
    let wrong = || format!("{text} is not a {what}. It goes from {from} to {to}, such as {from}, {from}-{to} or *.");
    let one = |t: &str| {
        let named = names.iter().position(|n| t.eq_ignore_ascii_case(n)).and_then(|p| i8::try_from(p).ok());
        let n = named.map(|p| p + from).or_else(|| t.parse().ok()).ok_or_else(wrong)?;
        if (from..=to).contains(&n) { Ok(n) } else { Err(wrong()) }
    };
    let mut all = Vec::new();
    for part in text.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((r, s)) => (r, s.parse::<usize>().ok().filter(|s| *s > 0).ok_or_else(wrong)?),
            None => (part, 1),
        };
        let (first, last) = match range.split_once('-') {
            _ if range == "*" => (from, to),
            Some((a, b)) => (one(a)?, one(b)?),
            None if part.contains('/') => (one(range)?, to),
            None => (one(range)?, one(range)?),
        };
        if first > last {
            return Err(wrong());
        }
        all.extend((first..=last).step_by(step));
    }
    all.sort_unstable();
    all.dedup();
    Ok(all)
}

pub fn read(text: &str, zone: Option<&str>) -> Result<Schedule, String> {
    let parts: Vec<&str> = text.split_whitespace().collect();
    let [minute, hour, day, month, weekday] = parts[..] else {
        return Err("A schedule has five parts: minute, hour, day of the month, month and day of the week. \
                    0 9 * * mon-fri is 9:00 on working days."
            .into());
    };
    let zone = match zone {
        None => TimeZone::UTC,
        Some(z) => TimeZone::get(z)
            .map_err(|_| format!("There is no time zone called {z}. One is America/Argentina/Buenos_Aires."))?,
    };
    let mut weekdays = field(weekday, "day of the week", 0, 7, &WEEKDAYS)?;
    // Sunday is both 0 and 7.
    weekdays.iter_mut().for_each(|d| *d %= 7);
    weekdays.sort_unstable();
    weekdays.dedup();
    let hours = field(hour, "hour", 0, 23, &[])?;
    let s = Schedule {
        minutes: field(minute, "minute", 0, 59, &[])?,
        every_hour: hours.len() == 24,
        hours,
        days: field(day, "day of the month", 1, 31, &[])?,
        months: field(month, "month", 1, 12, &MONTHS)?,
        weekdays,
        either_day: !day.starts_with('*') && !weekday.starts_with('*'),
        zone,
    };
    let longest = |m: &i8| if *m == 2 { 29 } else { 30 + i8::from([1, 3, 5, 7, 8, 10, 12].contains(m)) };
    if !s.either_day && s.months.iter().all(|m| s.days.iter().all(|d| *d > longest(m))) {
        return Err("There is no such day in these months. Choose a day that at least one of them has.".into());
    }
    Ok(s)
}

impl Schedule {
    fn on(&self, d: Date) -> bool {
        let day = self.days.contains(&d.day());
        let weekday = self.weekdays.contains(&d.weekday().to_sunday_zero_offset());
        self.months.contains(&d.month()) && if self.either_day { day || weekday } else { day && weekday }
    }

    /// The first time after `after`, both in milliseconds. A time that the clock skips in spring
    /// is moved to just after the gap. One that comes twice in autumn counts the first time,
    /// except on a schedule for every hour, which goes on hour by hour.
    pub fn next(&self, after: u64) -> Option<u64> {
        let after = Timestamp::from_millisecond(i64::try_from(after).ok()?).ok()?;
        // A clock can be moved past midnight, so the day before may still have a time to come.
        let mut day = self.zone.to_datetime(after).date().yesterday().ok()?;
        // Long enough for February 29 on a given weekday, across a century without a leap day.
        for _ in 0..366 * 41 {
            if self.on(day) {
                let mut best: Option<Timestamp> = None;
                for (hour, minute) in self.hours.iter().flat_map(|h| self.minutes.iter().map(move |m| (*h, *m))) {
                    let at = self.zone.to_ambiguous_timestamp(day.to_datetime(Time::new(hour, minute, 0, 0).ok()?));
                    let twice_or_never = at.is_ambiguous() && self.every_hour;
                    let gap = matches!(at.offset(), AmbiguousOffset::Gap { .. });
                    let times = match (twice_or_never, gap) {
                        // The hour that is skipped has no turn of its own.
                        (true, true) => [None, None],
                        (true, false) => [at.earlier().ok(), at.later().ok()],
                        _ => [at.compatible().ok(), None],
                    };
                    let next = times.into_iter().flatten().filter(|t| *t > after).min();
                    best = [best, next].into_iter().flatten().min();
                }
                if let Some(t) = best {
                    return u64::try_from(t.as_millisecond()).ok();
                }
            }
            day = day.tomorrow().ok()?;
        }
        None
    }
}

/// The day of a moment in UTC, such as `2026-12-23`.
pub fn day(at: u64) -> String {
    let at = i64::try_from(at).ok().and_then(|at| jiff::Timestamp::from_millisecond(at).ok()).unwrap_or_default();
    at.strftime("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use proptest::prelude::*;

    fn at(s: &str) -> u64 {
        s.parse::<Timestamp>().unwrap().as_millisecond().try_into().unwrap()
    }
    fn runs(text: &str, zone: &str, after: &str, count: usize) -> Vec<String> {
        let s = read(text, Some(zone)).unwrap();
        let mut now = at(after);
        let times = std::iter::from_fn(|| {
            now = s.next(now)?;
            Some(Timestamp::from_millisecond(now.try_into().unwrap()).unwrap().to_string())
        });
        times.take(count).collect()
    }

    #[test]
    fn a_schedule_follows_the_clock_on_the_wall() {
        let ba = "America/Argentina/Buenos_Aires";
        // Friday, then over the weekend. Nine in the morning there is noon in UTC.
        assert_eq!(
            runs("0 9 * * mon-fri", ba, "2026-12-25T12:00:00Z", 2),
            ["2026-12-28T12:00:00Z", "2026-12-29T12:00:00Z"]
        );
        // Every day at 2:30 in Berlin: moved past the hour that is skipped, and once in the hour
        // that comes twice.
        let berlin = "Europe/Berlin";
        assert_eq!(
            runs("30 2 * * *", berlin, "2026-03-28T12:00:00Z", 2),
            ["2026-03-29T01:30:00Z", "2026-03-30T00:30:00Z"]
        );
        assert_eq!(
            runs("30 2 * * *", berlin, "2026-10-24T12:00:00Z", 2),
            ["2026-10-25T00:30:00Z", "2026-10-26T01:30:00Z"]
        );
        // Every hour stays every hour.
        for start in ["2026-03-28T23:30:00Z", "2026-10-24T22:30:00Z"] {
            let times: Vec<u64> = runs("0 * * * *", berlin, start, 6).iter().map(|t| at(t)).collect();
            assert!(times.windows(2).all(|w| w[1] - w[0] == 3_600_000), "{times:?}");
        }
        assert_eq!(runs("0 0 29 2 *", "UTC", "2096-03-01T00:00:00Z", 1), ["2104-02-29T00:00:00Z"]);
        // With both days given, either is enough.
        assert_eq!(
            runs("0 0 1 * sun", "UTC", "2026-12-24T00:00:00Z", 3),
            ["2026-12-27T00:00:00Z", "2027-01-01T00:00:00Z", "2027-01-03T00:00:00Z"]
        );
    }

    #[test]
    fn a_schedule_that_makes_no_sense_is_refused() {
        for bad in ["", "* * * *", "60 * * * *", "* 24 * * *", "* * 0 * *", "5-1 * * * *", "*/0 * * * *", "0 0 31 2 *"]
        {
            assert!(read(bad, None).is_err(), "{bad}");
        }
        assert!(read("0 9 * * *", Some("Mars/Olympus")).unwrap_err().contains("Mars/Olympus"));
    }

    proptest! {
        /// Compared with looking at every single minute. Zones whose clocks change are above.
        #[test]
        fn the_next_time_is_the_first_minute_that_fits(
            minute in prop_oneof![Just("*".to_owned()), (0..60).prop_map(|m: i32| m.to_string()), Just("*/7".into())],
            hour in prop_oneof![Just("*".to_owned()), (0..24).prop_map(|m: i32| m.to_string()), Just("8-18/3".into())],
            day in prop_oneof![Just("*".to_owned()), (1..28).prop_map(|m: i32| m.to_string())],
            weekday in prop_oneof![Just("*".to_owned()), (0..8).prop_map(|m: i32| m.to_string())],
            start in 0u64..2_000_000_000,
        ) {
            let s = read(&format!("{minute} {hour} {day} * {weekday}"), Some("America/Bogota")).unwrap();
            let start = 1_600_000_000_000 + start * 100;
            let fits = |t: &u64| {
                let z = Timestamp::from_millisecond((*t).try_into().unwrap()).unwrap().to_zoned(s.zone.clone());
                let is = |f: &str, n: i8, from: i8, to: i8| field(f, "part", from, to, &[]).unwrap().contains(&n);
                let w = z.weekday().to_sunday_zero_offset();
                let weekday_fits = is(&weekday, w, 0, 7) || (w == 0 && weekday == "7");
                let day_fits = is(&day, z.day(), 1, 31);
                let today = if day != "*" && weekday != "*" { day_fits || weekday_fits } else { day_fits && weekday_fits };
                is(&minute, z.minute(), 0, 59) && is(&hour, z.hour(), 0, 23) && today
            };
            let first = (start / 60_000 + 1..).map(|m| m * 60_000).find(fits);
            prop_assert_eq!(s.next(start), first);
        }
    }
}
