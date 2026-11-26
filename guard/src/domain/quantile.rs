//! Distribution-free interval for a quantile, from order statistics.
//! For n sorted values, the p75's 95% interval lies between two ranks found from the binomial
//! normal approximation. Each rank is kept as the fraction rank / n and read back at rank
//! ceil(f * n), the rule Postgres `percentile_disc(f)` uses, so a SQL cross-check gives the same values.

use super::difference::PageView;
use super::report::P75;
use serde::Serialize;
use std::collections::BTreeMap;

pub const Q75: f64 = 0.75;
const Z95: f64 = 1.959_964;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RankFractions {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
}

/// None below 2 values: there is no interval to speak of.
pub fn rank_fractions(n: u64, q: f64) -> Option<RankFractions> {
    if n < 2 {
        return None;
    }
    let nf = n as f64;
    let spread = Z95 * (nf * q * (1.0 - q)).sqrt();
    let to_fraction = |rank: f64| rank.clamp(1.0, nf) / nf;
    Some(RankFractions {
        low: to_fraction((nf * q - spread).floor()),
        mid: to_fraction((nf * q).ceil()),
        high: to_fraction((nf * q + spread).ceil()),
    })
}

/// Each arm's p75 and its interval from its measured page views; arms under 2 views are left out.
pub fn arm_p75s(views: &[PageView]) -> Vec<(String, P75)> {
    let mut by_arm: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for v in views {
        by_arm.entry(&v.variant).or_default().push(v.ms);
    }
    by_arm
        .into_iter()
        .filter_map(|(variant, mut ms)| p75_interval(&mut ms).map(|p| (variant.to_string(), p)))
        .collect()
}

/// The p75 and its 95% interval of `values` (reordered in place); None below 2 values.
pub fn p75_interval(values: &mut [f64]) -> Option<P75> {
    let r = rank_fractions(values.len() as u64, Q75)?;
    values.sort_unstable_by(f64::total_cmp);
    let at = |f: f64| values[rank_index(values.len(), f)];
    Some(P75 {
        low: at(r.low),
        p75: at(r.mid),
        high: at(r.high),
    })
}

/// Zero-based index of the value at rank ceil(q * n), clamped to the ends, as `percentile_disc` picks it.
pub(crate) fn rank_index(n: usize, q: f64) -> usize {
    ((q * n as f64).ceil() as usize).clamp(1, n) - 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(variant: &str, ms: f64) -> PageView {
        PageView {
            variant: variant.into(),
            visitor: format!("{variant}-{ms}"),
            ms,
        }
    }

    #[test]
    fn p75_and_interval_at_the_percentile_disc_ranks() {
        // 60 values 2000..2590: rank 45 -> 2440; interval ranks 38 and 52 -> 2370 and 2510.
        let mut values: Vec<f64> = (0..60).rev().map(|i| 2000.0 + i as f64 * 10.0).collect();
        assert_eq!(
            p75_interval(&mut values),
            Some(P75 {
                low: 2370.0,
                p75: 2440.0,
                high: 2510.0
            })
        );
        assert_eq!(p75_interval(&mut [5.0]), None);
    }

    #[test]
    fn one_interval_per_arm_with_at_least_two_views() {
        let views = [
            view("ssr", 3.0),
            view("control", 1.0),
            view("ssr", 1.0),
            view("lone", 9.0),
            view("control", 2.0),
        ];
        let p75s = arm_p75s(&views);
        let arms: Vec<&str> = p75s.iter().map(|(v, _)| v.as_str()).collect();
        assert_eq!(arms, ["control", "ssr"]);
        assert_eq!(p75s[1].1.p75, 3.0);
    }

    #[test]
    fn interval_brackets_the_p75_rank() {
        let r = rank_fractions(100, Q75).unwrap();
        assert_eq!(r.mid, 0.75);
        assert_eq!(r.low, 0.66); // 75 - 8.49 -> rank 66
        assert_eq!(r.high, 0.84); // 75 + 8.49 -> rank 84
    }

    #[test]
    fn small_samples_clamp_to_the_ends() {
        let r = rank_fractions(3, Q75).unwrap();
        assert_eq!(r.low, 1.0 / 3.0);
        assert_eq!(r.high, 1.0);
    }

    #[test]
    fn no_interval_below_two_values() {
        assert_eq!(rank_fractions(1, Q75), None);
        assert_eq!(rank_fractions(0, Q75), None);
    }

    #[test]
    fn interval_narrows_as_n_grows() {
        let small = rank_fractions(100, Q75).unwrap();
        let large = rank_fractions(10_000, Q75).unwrap();
        assert!(large.high - large.low < small.high - small.low);
    }
}
