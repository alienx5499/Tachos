//! Joins the per-arm numbers from the store into one report. Pure: same inputs, same report.

use super::difference::P75Diff;
use super::health::{Health, HealthStatus, decide};
use super::loss::{LossCheck, ViewCounts, check_loss, loss_rate};
use super::plan::{Plan, PlanVerdict, verdict};
use super::split::{SplitCheck, check_split};
use chrono::{DateTime, Utc};
use serde::Serialize;

/// One row of the counts query.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmCounts {
    pub variant: String,
    /// Identities with a single-variant exposure (Flagsmith quarantines the rest).
    pub exposed: u64,
    pub page_views: u64,
    pub measured_views: u64,
    pub lcp_n: u64,
    pub lcp_sum: f64,
}

/// One row of the percentile query, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct P75 {
    pub low: f64,
    pub p75: f64,
    pub high: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ArmResult {
    pub variant: String,
    pub exposed: u64,
    pub page_views: u64,
    pub measured_views: u64,
    pub loss_rate: Option<f64>,
    pub lcp_p75: Option<P75>,
    /// Mean over measured page views.
    pub lcp_mean: Option<f64>,
    /// The same sum spread over every page view, as if a lost measurement were 0 ms.
    pub lcp_mean_if_lost_were_zero: Option<f64>,
    /// This arm's p75 minus control's, with its interval; None for control and for arms still short of visitors.
    pub p75_diff_vs_control: Option<P75Diff>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub flag: String,
    pub hypothesis: String,
    pub environment_label: String,
    pub generated_at: DateTime<Utc>,
    pub arms: Vec<ArmResult>,
    pub split: SplitCheck,
    pub loss: LossCheck,
    pub plan: PlanVerdict,
    pub guardrail_p75_regression_ms: f64,
    /// The verdict the guard posts to Flagsmith, so readers need not re-derive it.
    pub health: Health,
}

pub fn assemble(
    plan: &Plan,
    counts: &[ArmCounts],
    p75s: &[(String, P75)],
    diffs: &[(String, P75Diff)],
    now: DateTime<Utc>,
) -> Report {
    let arms: Vec<ArmResult> = counts.iter().map(|c| arm_result(c, p75s, diffs)).collect();
    let (observed, weights) = planned_split(plan, counts);
    let views: Vec<ViewCounts> = counts
        .iter()
        .map(|c| ViewCounts {
            page_views: c.page_views,
            measured: c.measured_views,
        })
        .collect();
    let measured: Vec<u64> = counts.iter().map(|c| c.lcp_n).collect();
    let mut report = Report {
        flag: plan.flag.clone(),
        hypothesis: plan.hypothesis.clone(),
        environment_label: plan.environment_label.clone(),
        generated_at: now,
        arms,
        split: check_split(&observed, &weights),
        loss: check_loss(&views),
        plan: verdict(plan, &measured, now),
        guardrail_p75_regression_ms: plan.guardrail_p75_regression_ms,
        health: Health {
            status: HealthStatus::Healthy,
            reasons: vec![],
        },
    };
    report.health = decide(&report, plan);
    report
}

fn arm_result(c: &ArmCounts, p75s: &[(String, P75)], diffs: &[(String, P75Diff)]) -> ArmResult {
    ArmResult {
        variant: c.variant.clone(),
        exposed: c.exposed,
        page_views: c.page_views,
        measured_views: c.measured_views,
        loss_rate: loss_rate(ViewCounts {
            page_views: c.page_views,
            measured: c.measured_views,
        }),
        lcp_p75: p75s.iter().find(|(v, _)| *v == c.variant).map(|(_, p)| *p),
        lcp_mean: (c.lcp_n > 0).then(|| c.lcp_sum / c.lcp_n as f64),
        lcp_mean_if_lost_were_zero: (c.page_views >= c.lcp_n && c.page_views > 0)
            .then(|| c.lcp_sum / c.page_views as f64),
        p75_diff_vs_control: diffs.iter().find(|(v, _)| *v == c.variant).map(|(_, d)| *d),
    }
}

/// Planned variants in plan order; an arm with no exposures yet counts as 0.
fn planned_split(plan: &Plan, counts: &[ArmCounts]) -> (Vec<u64>, Vec<f64>) {
    let observed = plan
        .variants
        .iter()
        .map(|v| {
            counts
                .iter()
                .find(|c| &c.variant == v)
                .map_or(0, |c| c.exposed)
        })
        .collect();
    (observed, plan.weights.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::plan::sample_plan;

    fn counts(variant: &str, exposed: u64, views: u64, measured: u64, sum: f64) -> ArmCounts {
        ArmCounts {
            variant: variant.into(),
            exposed,
            page_views: views,
            measured_views: measured,
            lcp_n: measured,
            lcp_sum: sum,
        }
    }

    #[test]
    fn zero_fill_lowers_the_mean_of_the_arm_that_loses_measurements() {
        let now = "2026-11-27T00:00:00Z".parse().unwrap();
        let rows = [
            counts("control", 90, 100, 90, 90.0 * 2000.0),
            counts("ssr", 100, 100, 100, 100.0 * 1800.0),
        ];
        let r = assemble(&sample_plan(), &rows, &[], &[], now);
        assert_eq!(r.arms[0].lcp_mean, Some(2000.0));
        assert_eq!(r.arms[0].lcp_mean_if_lost_were_zero, Some(1800.0));
        assert_eq!(r.arms[1].lcp_mean_if_lost_were_zero, Some(1800.0));
    }

    #[test]
    fn missing_arm_counts_as_zero_in_the_split_check() {
        let now = "2026-11-27T00:00:00Z".parse().unwrap();
        let r = assemble(
            &sample_plan(),
            &[counts("control", 150, 150, 150, 1.0)],
            &[],
            &[],
            now,
        );
        assert!(matches!(
            r.split,
            SplitCheck::Checked { mismatch: true, .. }
        ));
    }

    #[test]
    fn attaches_each_arms_p75() {
        let now = "2026-11-27T00:00:00Z".parse().unwrap();
        let p = P75 {
            low: 1900.0,
            p75: 2000.0,
            high: 2100.0,
        };
        let r = assemble(
            &sample_plan(),
            &[counts("ssr", 1, 1, 1, 1.0)],
            &[("ssr".into(), p)],
            &[],
            now,
        );
        assert_eq!(r.arms[0].lcp_p75, Some(p));
    }
}
