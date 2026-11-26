//! Sample ratio check: are exposures split across arms the way the experiment intended?
//! Same floor and threshold as Flagsmith (checked from 100 identities, warn at p < 0.001).

use serde::Serialize;
use statrs::distribution::{ChiSquared, ContinuousCDF};

pub const MIN_TOTAL: u64 = 100;
pub const ALARM_P: f64 = 0.001;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SplitCheck {
    NotEnoughData { total: u64, need: u64 },
    Checked { p_value: f64, mismatch: bool },
}

/// `observed[i]` identities against `weights[i]` (any positive scale). Equal lengths, at least 2 arms.
pub fn check_split(observed: &[u64], weights: &[f64]) -> SplitCheck {
    let total: u64 = observed.iter().sum();
    if total < MIN_TOTAL || observed.len() < 2 || observed.len() != weights.len() {
        return SplitCheck::NotEnoughData {
            total,
            need: MIN_TOTAL,
        };
    }
    let p_value = chi_square_p(observed, weights, total);
    SplitCheck::Checked {
        p_value,
        mismatch: p_value < ALARM_P,
    }
}

fn chi_square_p(observed: &[u64], weights: &[f64], total: u64) -> f64 {
    let weight_sum: f64 = weights.iter().sum();
    let statistic: f64 = observed
        .iter()
        .zip(weights)
        .map(|(&o, &w)| {
            let expected = total as f64 * w / weight_sum;
            (o as f64 - expected).powi(2) / expected
        })
        .sum();
    upper_tail(statistic, (observed.len() - 1) as f64)
}

pub(crate) fn upper_tail(statistic: f64, degrees: f64) -> f64 {
    let dist = ChiSquared::new(degrees).expect("degrees of freedom are positive");
    1.0 - dist.cdf(statistic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_split_passes() {
        let SplitCheck::Checked { p_value, mismatch } = check_split(&[500, 510], &[1.0, 1.0])
        else {
            panic!()
        };
        assert!(p_value > 0.7);
        assert!(!mismatch);
    }

    #[test]
    fn lopsided_split_alarms() {
        // 600 vs 400 on a 50/50 plan: chi-square 40, p about 2.5e-10
        let SplitCheck::Checked { p_value, mismatch } = check_split(&[600, 400], &[1.0, 1.0])
        else {
            panic!()
        };
        assert!(p_value < 1e-9);
        assert!(mismatch);
    }

    #[test]
    fn honours_planned_weights() {
        let SplitCheck::Checked { mismatch, .. } = check_split(&[900, 100], &[90.0, 10.0]) else {
            panic!()
        };
        assert!(!mismatch);
    }

    #[test]
    fn waits_for_one_hundred_identities() {
        assert_eq!(
            check_split(&[40, 59], &[1.0, 1.0]),
            SplitCheck::NotEnoughData {
                total: 99,
                need: 100
            }
        );
    }
}
