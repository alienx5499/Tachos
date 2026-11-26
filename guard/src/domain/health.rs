//! Turns a report into the Feature Health state Flagsmith shows on the flag.

use super::loss::LossCheck;
use super::plan::Plan;
use super::report::Report;
use super::split::SplitCheck;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Healthy,
    Unhealthy,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Health {
    pub status: HealthStatus,
    pub reasons: Vec<String>,
}

pub fn decide(report: &Report, plan: &Plan) -> Health {
    let reasons: Vec<String> = [split_reason(&report.split), loss_reason(&report.loss)]
        .into_iter()
        .flatten()
        .chain(guardrail_reasons(report, plan))
        .collect();
    let status = if reasons.is_empty() {
        HealthStatus::Healthy
    } else {
        HealthStatus::Unhealthy
    };
    Health { status, reasons }
}

/// Post to Flagsmith only when the state flips, so the dashboard history stays readable.
pub fn needs_notice(previous: Option<HealthStatus>, next: HealthStatus) -> bool {
    previous != Some(next)
}

fn split_reason(split: &SplitCheck) -> Option<String> {
    match split {
        SplitCheck::Checked {
            p_value,
            mismatch: true,
        } => Some(format!(
            "Exposures are not split as planned (p = {p_value:.2e})"
        )),
        _ => None,
    }
}

fn loss_reason(loss: &LossCheck) -> Option<String> {
    match loss {
        LossCheck::Checked {
            p_value,
            imbalanced: true,
        } => Some(format!(
            "One arm loses more measurements (p = {p_value:.2e})"
        )),
        _ => None,
    }
}

/// Unhealthy only when even the low end of the difference is past the guardrail: the best case is still too slow.
fn guardrail_reasons<'a>(report: &'a Report, plan: &'a Plan) -> impl Iterator<Item = String> + 'a {
    let limit = plan.guardrail_p75_regression_ms;
    report
        .arms
        .iter()
        .filter(|a| a.variant != plan.control)
        .filter_map(move |arm| {
            let d = arm.p75_diff_vs_control?;
            (d.low > limit).then(|| {
                format!(
                    "{} is slower than {} by {:.0} to {:.0} ms at p75 (guardrail {limit:.0} ms)",
                    arm.variant, plan.control, d.low, d.high
                )
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::difference::{METHOD, P75Diff};
    use crate::domain::plan::sample_plan;
    use crate::domain::report::{ArmCounts, assemble};

    fn report_with(diff: Option<P75Diff>, exposed: (u64, u64)) -> Report {
        let row = |v: &str, e: u64| ArmCounts {
            variant: v.into(),
            exposed: e,
            page_views: 10,
            measured_views: 10,
            lcp_n: 10,
            lcp_sum: 1.0,
        };
        let now = "2026-11-27T00:00:00Z".parse().unwrap();
        let diffs: Vec<_> = diff.into_iter().map(|d| ("ssr".to_string(), d)).collect();
        assemble(
            &sample_plan(),
            &[row("control", exposed.0), row("ssr", exposed.1)],
            &[],
            &diffs,
            now,
        )
    }

    const fn d(low: f64, mid: f64, high: f64) -> Option<P75Diff> {
        Some(P75Diff {
            low,
            mid,
            high,
            method: METHOD,
        })
    }

    #[test]
    fn healthy_when_nothing_is_wrong() {
        let r = report_with(d(-500.0, -400.0, -300.0), (500, 500));
        assert_eq!(
            decide(&r, &sample_plan()),
            Health {
                status: HealthStatus::Healthy,
                reasons: vec![]
            }
        );
    }

    #[test]
    fn unhealthy_when_even_the_best_case_is_past_the_guardrail() {
        let r = report_with(d(580.0, 650.0, 720.0), (500, 500));
        let h = decide(&r, &sample_plan());
        assert_eq!(h.status, HealthStatus::Unhealthy);
        assert_eq!(
            h.reasons,
            vec![
                "ssr is slower than control by 580 to 720 ms at p75 (guardrail 500 ms)".to_string()
            ]
        );
    }

    #[test]
    fn healthy_while_the_low_end_is_within_the_guardrail() {
        // Mid and high are past 500 ms, but the data cannot rule out a smaller slowdown yet.
        let r = report_with(d(380.0, 550.0, 720.0), (500, 500));
        assert_eq!(decide(&r, &sample_plan()).status, HealthStatus::Healthy);
    }

    #[test]
    fn healthy_without_an_interval_yet() {
        assert_eq!(
            decide(&report_with(None, (500, 500)), &sample_plan()).status,
            HealthStatus::Healthy
        );
    }

    #[test]
    fn unhealthy_on_a_split_mismatch() {
        let r = report_with(None, (600, 400));
        assert_eq!(decide(&r, &sample_plan()).status, HealthStatus::Unhealthy);
    }

    #[test]
    fn notices_only_on_change() {
        assert!(needs_notice(None, HealthStatus::Healthy));
        assert!(!needs_notice(
            Some(HealthStatus::Healthy),
            HealthStatus::Healthy
        ));
        assert!(needs_notice(
            Some(HealthStatus::Healthy),
            HealthStatus::Unhealthy
        ));
    }
}
