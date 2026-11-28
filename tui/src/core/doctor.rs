//! The doctor's checklist, decided from one fetch. Only Fail items make the exit code 1.

use super::dashboard::{Mark, check, sample};
use super::format::ago;
use super::report::{HealthStatus, Report};
use chrono::{DateTime, Utc};

/// The guard rebuilds the report every 60 s by default; five missed rounds means it is stuck.
pub const MAX_AGE_SECONDS: i64 = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    /// Worth a look, not a failure (still collecting, stopped short).
    Note,
    Fail,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: &'static str,
    pub verdict: Verdict,
    pub detail: String,
}

pub const NAMES: [&str; 5] = [
    "Guard reachable",
    "Report fresh",
    "Plan state",
    "Split and loss checks",
    "Feature Health",
];

/// Every item after the reach check, from the report the guard returned.
pub fn items(report: &Report, now: DateTime<Utc>) -> Vec<Item> {
    let age = (now - report.generated_at).num_seconds();
    let plan = sample(&report.plan);
    let split = check(report.split);
    let loss = check(report.loss);
    let marks = [split.mark, loss.mark];
    let (health_verdict, health_detail) = match &report.health {
        None => (
            Verdict::Note,
            "this guard does not report Feature Health".into(),
        ),
        Some(h) if h.status == HealthStatus::Healthy => (Verdict::Pass, "Healthy".into()),
        Some(h) => (
            Verdict::Fail,
            format!("Unhealthy: {}", h.reasons.join("; ")),
        ),
    };
    vec![
        Item {
            name: NAMES[1],
            verdict: if age <= MAX_AGE_SECONDS {
                Verdict::Pass
            } else {
                Verdict::Fail
            },
            detail: format!(
                "built {} ({})",
                ago(age),
                report.generated_at.format("%H:%M:%S UTC")
            ),
        },
        Item {
            name: NAMES[2],
            verdict: if plan.mark == Mark::Fine {
                Verdict::Pass
            } else {
                Verdict::Note
            },
            detail: plan.text,
        },
        Item {
            name: NAMES[3],
            verdict: if marks.contains(&Mark::Problem) {
                Verdict::Fail
            } else if marks.contains(&Mark::Waiting) {
                Verdict::Note
            } else {
                Verdict::Pass
            },
            detail: format!("split {}, loss {}", split.text, loss.text),
        },
        Item {
            name: NAMES[4],
            verdict: health_verdict,
            detail: format!(
                "{health_detail} (flag {}, {})",
                report.flag, report.environment_label
            ),
        },
    ]
}

pub fn exit_code(items: &[Item]) -> i32 {
    i32::from(items.iter().any(|i| i.verdict == Verdict::Fail))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::core::fixtures::{FINAL, LOADTEST, READING};

    fn at(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    #[test]
    fn fresh_healthy_ready_report_passes() {
        let r = Report::from_json(FINAL).unwrap();
        let items = items(&r, at("2026-11-27T14:43:00Z"));
        assert!(
            items.iter().all(|i| i.verdict == Verdict::Pass),
            "{items:?}"
        );
        assert_eq!(exit_code(&items), 0);
    }

    #[test]
    fn stale_report_fails() {
        let r = Report::from_json(FINAL).unwrap();
        let items = items(&r, at("2026-11-27T15:00:00Z"));
        assert_eq!(items[0].verdict, Verdict::Fail);
        assert_eq!(exit_code(&items), 1);
    }

    #[test]
    fn unhealthy_fails_with_the_reason() {
        let r = Report::from_json(LOADTEST).unwrap();
        let items = items(&r, r.generated_at);
        assert_eq!(items[3].verdict, Verdict::Fail);
        assert!(items[3].detail.contains("guardrail 500 ms"));
        assert_eq!(exit_code(&items), 1);
    }

    #[test]
    fn missing_health_is_a_note_not_a_failure() {
        let r = Report::from_json(READING).unwrap();
        let items = items(&r, r.generated_at);
        assert_eq!(items[3].verdict, Verdict::Note);
        assert_eq!(exit_code(&items), 0);
    }
}
