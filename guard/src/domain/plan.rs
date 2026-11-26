//! The plan is written before data: what is tested, how many visitors per arm, when it stops.
//! The verdict answers one question: may anyone read the result as a decision yet?

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Plan {
    pub hypothesis: String,
    pub flag: String,
    pub environment_key: String,
    /// "production" for the real experiment; anything else is shown as a load test.
    pub environment_label: String,
    pub control: String,
    pub variants: Vec<String>,
    pub weights: Vec<f64>,
    pub min_per_arm: u64,
    pub start_at: DateTime<Utc>,
    pub stop_at: DateTime<Utc>,
    /// Unhealthy when an arm's p75 is surely worse than control's by more than this.
    pub guardrail_p75_regression_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PlanVerdict {
    /// Peeking now inflates false wins; keep collecting.
    TooEarly {
        have_per_arm: u64,
        need_per_arm: u64,
        stop_at: DateTime<Utc>,
    },
    /// Planned sample reached: the result may be read once.
    Ready,
    /// Stop date passed without the planned sample: report the interval, claim no winner.
    StoppedShort {
        have_per_arm: u64,
        need_per_arm: u64,
    },
}

/// Why a plan cannot be followed, or None when it can.
pub fn problem(plan: &Plan) -> Option<&'static str> {
    if plan.variants.len() < 2 {
        return Some("needs at least two variants");
    }
    if plan.variants.len() != plan.weights.len() || plan.weights.iter().any(|w| *w <= 0.0) {
        return Some("one positive weight per variant");
    }
    if !plan.variants.contains(&plan.control) {
        return Some("control must be one of the variants");
    }
    if plan.stop_at <= plan.start_at {
        return Some("stop_at must be after start_at");
    }
    None
}

pub fn verdict(plan: &Plan, measured_per_arm: &[u64], now: DateTime<Utc>) -> PlanVerdict {
    let have = measured_per_arm.iter().copied().min().unwrap_or(0);
    if have >= plan.min_per_arm {
        return PlanVerdict::Ready;
    }
    if now >= plan.stop_at {
        return PlanVerdict::StoppedShort {
            have_per_arm: have,
            need_per_arm: plan.min_per_arm,
        };
    }
    PlanVerdict::TooEarly {
        have_per_arm: have,
        need_per_arm: plan.min_per_arm,
        stop_at: plan.stop_at,
    }
}

#[cfg(test)]
pub(crate) fn sample_plan() -> Plan {
    let at = |s: &str| s.parse::<DateTime<Utc>>().unwrap();
    Plan {
        hypothesis: "Rendering the first screen on the server lowers LCP".into(),
        flag: "ssr_first_screen".into(),
        environment_key: "env".into(),
        environment_label: "production".into(),
        control: "control".into(),
        variants: vec!["control".into(), "ssr".into()],
        weights: vec![50.0, 50.0],
        min_per_arm: 280,
        start_at: at("2026-11-26T03:00:00Z"),
        stop_at: at("2026-11-29T09:00:00Z"),
        guardrail_p75_regression_ms: 500.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_early_shows_what_is_missing() {
        let plan = sample_plan();
        let now = "2026-11-27T00:00:00Z".parse().unwrap();
        assert_eq!(
            verdict(&plan, &[74, 80], now),
            PlanVerdict::TooEarly {
                have_per_arm: 74,
                need_per_arm: 280,
                stop_at: plan.stop_at
            }
        );
    }

    #[test]
    fn ready_once_every_arm_has_the_planned_sample() {
        let now = "2026-11-27T00:00:00Z".parse().unwrap();
        assert_eq!(
            verdict(&sample_plan(), &[280, 301], now),
            PlanVerdict::Ready
        );
    }

    #[test]
    fn stopped_short_after_the_stop_date() {
        let now = "2026-11-29T10:00:00Z".parse().unwrap();
        assert_eq!(
            verdict(&sample_plan(), &[120, 130], now),
            PlanVerdict::StoppedShort {
                have_per_arm: 120,
                need_per_arm: 280
            }
        );
    }

    #[test]
    fn a_followable_plan_has_no_problem() {
        assert_eq!(problem(&sample_plan()), None);
        let late_start = Plan {
            start_at: sample_plan().stop_at,
            ..sample_plan()
        };
        assert_eq!(problem(&late_start), Some("stop_at must be after start_at"));
    }

    #[test]
    fn no_arms_means_nothing_measured() {
        let now = "2026-11-27T00:00:00Z".parse().unwrap();
        assert!(matches!(
            verdict(&sample_plan(), &[], now),
            PlanVerdict::TooEarly {
                have_per_arm: 0,
                ..
            }
        ));
    }
}
