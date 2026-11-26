//! Measurement loss per arm: page views whose Web Vitals never arrived.
//! If one arm loses more, any verdict on what did arrive is biased, so the guard flags it.

use super::split::{ALARM_P, upper_tail};
use serde::Serialize;

pub const MIN_VIEWS_PER_ARM: u64 = 50;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewCounts {
    pub page_views: u64,
    pub measured: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum LossCheck {
    NotEnoughData { need_per_arm: u64 },
    Checked { p_value: f64, imbalanced: bool },
}

pub fn loss_rate(c: ViewCounts) -> Option<f64> {
    (c.page_views > 0).then(|| 1.0 - c.measured.min(c.page_views) as f64 / c.page_views as f64)
}

/// Chi-square test of homogeneity on the arms x {measured, lost} table.
pub fn check_loss(arms: &[ViewCounts]) -> LossCheck {
    if arms.len() < 2 || arms.iter().any(|a| a.page_views < MIN_VIEWS_PER_ARM) {
        return LossCheck::NotEnoughData {
            need_per_arm: MIN_VIEWS_PER_ARM,
        };
    }
    let views: u64 = arms.iter().map(|a| a.page_views).sum();
    let measured: u64 = arms.iter().map(|a| a.measured.min(a.page_views)).sum();
    let lost = views - measured;
    if measured == 0 || lost == 0 {
        return LossCheck::Checked {
            p_value: 1.0,
            imbalanced: false,
        };
    }
    let share_measured = measured as f64 / views as f64;
    let statistic: f64 = arms
        .iter()
        .map(|a| {
            let n = a.page_views as f64;
            let m = a.measured.min(a.page_views) as f64;
            let (em, el) = (n * share_measured, n * (1.0 - share_measured));
            (m - em).powi(2) / em + ((n - m) - el).powi(2) / el
        })
        .sum();
    let p_value = upper_tail(statistic, (arms.len() - 1) as f64);
    LossCheck::Checked {
        p_value,
        imbalanced: p_value < ALARM_P,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn vc(page_views: u64, measured: u64) -> ViewCounts {
        ViewCounts {
            page_views,
            measured,
        }
    }

    #[test]
    fn rate_is_share_of_views_without_vitals() {
        assert_eq!(loss_rate(vc(200, 150)), Some(0.25));
        assert_eq!(loss_rate(vc(0, 0)), None);
    }

    #[test]
    fn equal_loss_passes() {
        let LossCheck::Checked { imbalanced, .. } = check_loss(&[vc(400, 360), vc(400, 356)])
        else {
            panic!()
        };
        assert!(!imbalanced);
    }

    #[test]
    fn one_arm_losing_far_more_alarms() {
        let LossCheck::Checked {
            imbalanced,
            p_value,
        } = check_loss(&[vc(400, 380), vc(400, 300)])
        else {
            panic!()
        };
        assert!(imbalanced, "p = {p_value}");
    }

    #[test]
    fn waits_for_fifty_views_per_arm() {
        assert_eq!(
            check_loss(&[vc(400, 380), vc(49, 40)]),
            LossCheck::NotEnoughData { need_per_arm: 50 }
        );
    }

    #[test]
    fn no_loss_anywhere_is_fine() {
        assert_eq!(
            check_loss(&[vc(60, 60), vc(60, 60)]),
            LossCheck::Checked {
                p_value: 1.0,
                imbalanced: false
            }
        );
    }
}
