//! Query: read the store, compute the report. No writes.

use super::ports::{ExperimentStore, PortError, Window};
use crate::domain::difference::p75_diff;
use crate::domain::plan::Plan;
use crate::domain::quantile::arm_p75s;
use crate::domain::report::{Report, assemble};
use chrono::{DateTime, Utc};

pub async fn build_report(
    store: &impl ExperimentStore,
    plan: &Plan,
    now: DateTime<Utc>,
) -> Result<Report, PortError> {
    let window = Window {
        environment_key: plan.environment_key.clone(),
        flag: plan.flag.clone(),
        start: plan.start_at,
        end: now.min(plan.stop_at),
    };
    let counts = store.arm_counts(&window).await?;
    // The page views carry every measured LCP, so each arm's p75 comes from them, not another query.
    let views = store.page_views(&window).await?;
    let p75s = arm_p75s(&views);
    let diffs: Vec<_> = plan
        .variants
        .iter()
        .filter(|v| **v != plan.control)
        .filter_map(|v| p75_diff(&views, &plan.control, v).map(|d| (v.clone(), d)))
        .collect();
    Ok(assemble(plan, &counts, &p75s, &diffs, now))
}

#[cfg(test)]
pub(crate) mod fakes {
    use super::*;
    use crate::domain::difference::PageView;
    use crate::domain::report::ArmCounts;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct FakeStore {
        pub counts: Vec<ArmCounts>,
        pub views: Vec<PageView>,
        pub windows: Mutex<Vec<Window>>,
    }

    impl ExperimentStore for FakeStore {
        async fn arm_counts(&self, window: &Window) -> Result<Vec<ArmCounts>, PortError> {
            self.windows.lock().unwrap().push(window.clone());
            Ok(self.counts.clone())
        }
        async fn page_views(&self, _w: &Window) -> Result<Vec<PageView>, PortError> {
            Ok(self.views.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fakes::FakeStore;
    use super::*;
    use crate::domain::difference::PageView;
    use crate::domain::plan::sample_plan;
    use crate::domain::report::ArmCounts;

    fn arm(v: &str, n: u64) -> ArmCounts {
        ArmCounts {
            variant: v.into(),
            exposed: n,
            page_views: n,
            measured_views: n,
            lcp_n: n,
            lcp_sum: n as f64,
        }
    }

    #[tokio::test]
    async fn p75_only_for_arms_with_data() {
        let view = |variant: &str, ms: f64| PageView {
            variant: variant.into(),
            visitor: format!("{variant}-{ms}"),
            ms,
        };
        let store = FakeStore {
            counts: vec![arm("control", 3), arm("ssr", 1)],
            views: vec![
                view("control", 1.0),
                view("control", 2.0),
                view("control", 3.0),
                view("ssr", 9.0),
            ],
            ..Default::default()
        };
        let now = "2026-11-27T00:00:00Z".parse().unwrap();
        let report = build_report(&store, &sample_plan(), now).await.unwrap();
        assert_eq!(report.arms[0].lcp_p75.map(|p| p.p75), Some(3.0));
        assert!(report.arms[1].lcp_p75.is_none());
    }

    #[tokio::test]
    async fn adds_the_difference_against_control_for_each_variant() {
        let view = |variant: &str, i: usize, ms: f64| PageView {
            variant: variant.into(),
            visitor: format!("{variant}-{i}"),
            ms,
        };
        let views = (0..40)
            .flat_map(|i| {
                [
                    view("control", i, 2000.0 + i as f64),
                    view("ssr", i, 2600.0 + i as f64),
                ]
            })
            .collect();
        let store = FakeStore {
            counts: vec![arm("control", 40), arm("ssr", 40)],
            views,
            ..Default::default()
        };
        let report = build_report(
            &store,
            &sample_plan(),
            "2026-11-27T00:00:00Z".parse().unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(report.arms[0].p75_diff_vs_control, None);
        let d = report.arms[1].p75_diff_vs_control.unwrap();
        assert_eq!(d.mid, 600.0);
        assert!(d.low > 500.0);
        assert_eq!(
            report.health.status,
            crate::domain::health::HealthStatus::Unhealthy
        );
    }

    #[tokio::test]
    async fn window_ends_at_the_stop_date() {
        let store = FakeStore::default();
        let plan = sample_plan();
        build_report(&store, &plan, "2026-12-05T00:00:00Z".parse().unwrap())
            .await
            .unwrap();
        assert_eq!(store.windows.lock().unwrap()[0].end, plan.stop_at);
    }
}
