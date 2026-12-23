//! Whether a measured difference is real (EV-17).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "MeasuredDifference")]
pub enum Difference {
    /// The two overlap, so repeating could give the opposite.
    WithinVariation,
    Better,
    Worse,
    /// Too few repeats on one side to tell.
    Unknown,
}

/// The middle, and what nearly all repeats lie between.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MeasuredSpread")]
pub struct Spread {
    pub low: f64,
    pub middle: f64,
    pub high: f64,
    pub repeats: usize,
}

const ENOUGH: usize = 3;

pub fn spread(samples: &[f64]) -> Option<Spread> {
    let mut s: Vec<f64> = samples.iter().copied().filter(|x| x.is_finite()).collect();
    s.sort_by(f64::total_cmp);
    let last = s.len().checked_sub(1)?;
    // With many repeats, one in twenty at each end may be an accident. With few, all count.
    let cut = s.len() / 20;
    let middle = if s.len() % 2 == 1 { s[last / 2] } else { f64::midpoint(s[last / 2], s[last / 2 + 1]) };
    Some(Spread { low: s[cut], middle, high: s[last - cut], repeats: s.len() })
}

/// A difference is real only if what nearly all repeats lie between does not overlap.
pub fn compare(base: &[f64], now: &[f64], more_is_better: bool) -> Difference {
    let (Some(b), Some(n)) = (spread(base), spread(now)) else { return Difference::Unknown };
    if b.repeats < ENOUGH || n.repeats < ENOUGH {
        return Difference::Unknown;
    }
    let (more, less) = (n.low > b.high, n.high < b.low);
    match (more, less) {
        (false, false) => Difference::WithinVariation,
        (more, _) if more == more_is_better => Difference::Better,
        _ => Difference::Worse,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_difference_is_real_only_outside_of_the_variation() {
        let base = [10.0, 11.0, 12.0, 10.5];
        assert_eq!(compare(&base, &[11.5, 12.5, 14.0], false), Difference::WithinVariation);
        assert_eq!(compare(&base, &[12.5, 13.0, 14.0], false), Difference::Worse);
        assert_eq!(compare(&base, &[12.5, 13.0, 14.0], true), Difference::Better);
        assert_eq!(compare(&base, &[5.0, 5.5, 6.0], false), Difference::Better);
        assert_eq!(compare(&base, &[99.0, 98.0], false), Difference::Unknown);
        assert_eq!(compare(&[], &base, false), Difference::Unknown);
    }

    /// Two halves of the same measurements are not called different.
    #[test]
    fn noise_is_seldom_taken_for_a_difference() {
        let mut roll = 5_u64;
        let mut wrong = 0;
        for _ in 0..2000 {
            let mut some = || -> Vec<f64> {
                (0..10)
                    .map(|_| {
                        roll = roll.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                        100.0 + ((roll >> 40) % 1000) as f64 / 100.0
                    })
                    .collect()
            };
            let (a, b) = (some(), some());
            wrong += usize::from(compare(&a, &b, false) != Difference::WithinVariation);
        }
        assert!(wrong <= 2, "{wrong} of 2000");
    }
}
