//! The guard's GET /results body. Fields added later (diff, guardrail, health) are optional so older report files still load.

use chrono::{DateTime, Utc};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct P75 {
    pub low: f64,
    pub p75: f64,
    pub high: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct P75Diff {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Arm {
    pub variant: String,
    pub exposed: u64,
    pub page_views: u64,
    pub measured_views: u64,
    pub loss_rate: Option<f64>,
    pub lcp_p75: Option<P75>,
    #[serde(default)]
    pub lcp_mean: Option<f64>,
    #[serde(default)]
    pub p75_diff_vs_control: Option<P75Diff>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Check {
    NotEnoughData,
    Checked {
        p_value: f64,
        #[serde(alias = "mismatch", alias = "imbalanced")]
        bad: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Plan {
    TooEarly {
        have_per_arm: u64,
        need_per_arm: u64,
        stop_at: DateTime<Utc>,
    },
    Ready,
    StoppedShort {
        have_per_arm: u64,
        need_per_arm: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Healthy,
    Unhealthy,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Health {
    pub status: HealthStatus,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Report {
    pub flag: String,
    pub hypothesis: String,
    pub environment_label: String,
    pub generated_at: DateTime<Utc>,
    pub arms: Vec<Arm>,
    pub split: Check,
    pub loss: Check,
    pub plan: Plan,
    #[serde(default)]
    pub guardrail_p75_regression_ms: Option<f64>,
    #[serde(default)]
    pub health: Option<Health>,
}

impl Report {
    pub fn from_json(body: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn is_production(&self) -> bool {
        self.environment_label == "production"
    }

    /// Control is the arm without a difference against control; the rest are variants.
    pub fn control_and_variants(&self) -> Option<(&Arm, Vec<&Arm>)> {
        let control = self
            .arms
            .iter()
            .find(|a| a.p75_diff_vs_control.is_none())
            .or(self.arms.first())?;
        let variants = self
            .arms
            .iter()
            .filter(|a| !std::ptr::eq(*a, control))
            .collect();
        Some((control, variants))
    }

    /// Absolute p75 the guardrail allows: control's p75 plus the planned slowdown.
    pub fn guardrail_ms(&self) -> Option<f64> {
        let (control, _) = self.control_and_variants()?;
        Some(control.lcp_p75?.p75 + self.guardrail_p75_regression_ms?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::core::fixtures::{FINAL, READING};

    #[test]
    fn reads_the_current_report_shape() {
        let r = Report::from_json(FINAL).unwrap();
        let (control, variants) = r.control_and_variants().unwrap();
        assert_eq!(control.variant, "lazy");
        assert_eq!(variants[0].variant, "eager");
        assert_eq!(r.guardrail_ms(), Some(2032.0 + 500.0));
        assert!(matches!(r.split, Check::Checked { bad: false, .. }));
        assert_eq!(r.health.unwrap().status, HealthStatus::Healthy);
    }

    #[test]
    fn reads_an_older_report_without_diff_guardrail_or_health() {
        let r = Report::from_json(READING).unwrap();
        assert_eq!(r.control_and_variants().unwrap().0.variant, "eager");
        assert_eq!(r.guardrail_ms(), None);
        assert!(r.health.is_none());
    }

    #[test]
    fn reads_waiting_checks_and_an_early_plan() {
        let body = r#"{"flag":"f","hypothesis":"h","environment_label":"loadtest",
            "generated_at":"2026-11-27T00:00:00Z","arms":[],
            "split":{"state":"not_enough_data","total":3,"need":100},
            "loss":{"state":"not_enough_data","need_per_arm":50},
            "plan":{"state":"too_early","have_per_arm":3,"need_per_arm":400,"stop_at":"2026-12-01T00:00:00Z"}}"#;
        let r = Report::from_json(body).unwrap();
        assert_eq!(r.split, Check::NotEnoughData);
        assert!(matches!(
            r.plan,
            Plan::TooEarly {
                need_per_arm: 400,
                ..
            }
        ));
        assert!(!r.is_production());
        assert!(r.control_and_variants().is_none());
    }
}
