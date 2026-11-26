//! One refresh cycle. A failure keeps the previous report and health so the page never shows a half state.

use super::build_report::build_report;
use super::evaluate_health::evaluate_health;
use super::ports::{ExperimentStore, HealthNotifier};
use crate::domain::health::HealthStatus;
use crate::domain::plan::Plan;
use crate::domain::report::Report;
use chrono::{DateTime, Utc};
use std::sync::Arc;

/// Builds the report, hands it to `publish`, then tells Flagsmith if health changed. Returns the health in force.
pub async fn refresh_once(
    store: &impl ExperimentStore,
    plan: &Plan,
    notifier: Option<&impl HealthNotifier>,
    publish: impl FnOnce(Arc<Report>),
    previous: Option<HealthStatus>,
    now: DateTime<Utc>,
) -> Option<HealthStatus> {
    let report = match build_report(store, plan, now).await {
        Ok(r) => Arc::new(r),
        Err(e) => {
            tracing::error!(error = %e, "guard.report_failed");
            return previous;
        }
    };
    publish(report.clone());
    let Some(notifier) = notifier else {
        return previous;
    };
    match evaluate_health(&report, plan, previous, notifier).await {
        Ok(status) => Some(status),
        Err(e) => {
            tracing::error!(error = %e, "guard.health_notice_failed");
            previous
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::build_report::fakes::FakeStore;
    use crate::application::ports::{PortError, Window};
    use crate::domain::difference::PageView;
    use crate::domain::health::Health;
    use crate::domain::plan::sample_plan;
    use crate::domain::report::ArmCounts;
    use std::sync::Mutex;

    struct DownStore;

    impl ExperimentStore for DownStore {
        async fn arm_counts(&self, _w: &Window) -> Result<Vec<ArmCounts>, PortError> {
            Err(PortError::Store("down".into()))
        }
        async fn page_views(&self, _w: &Window) -> Result<Vec<PageView>, PortError> {
            Err(PortError::Store("down".into()))
        }
    }

    /// Records each notice; refuses every one when `refuse` is set.
    #[derive(Default)]
    struct Notices {
        sent: Mutex<usize>,
        refuse: bool,
    }

    impl HealthNotifier for Notices {
        async fn notify(&self, _f: &str, _e: &str, _h: &Health) -> Result<(), PortError> {
            *self.sent.lock().unwrap() += 1;
            if self.refuse {
                return Err(PortError::Notify("refused".into()));
            }
            Ok(())
        }
    }

    fn now() -> DateTime<Utc> {
        "2026-11-27T00:00:00Z".parse().unwrap()
    }

    const UNHEALTHY: Option<HealthStatus> = Some(HealthStatus::Unhealthy);

    #[tokio::test]
    async fn a_store_failure_keeps_the_previous_state_and_publishes_nothing() {
        let mut published = 0;
        let notices = Notices::default();
        let health = refresh_once(
            &DownStore,
            &sample_plan(),
            Some(&notices),
            |_| published += 1,
            UNHEALTHY,
            now(),
        )
        .await;
        assert_eq!((health, published), (UNHEALTHY, 0));
        assert_eq!(*notices.sent.lock().unwrap(), 0);
    }

    #[tokio::test]
    async fn without_a_notifier_it_publishes_and_keeps_the_previous_health() {
        let mut published = 0;
        let health = refresh_once(
            &FakeStore::default(),
            &sample_plan(),
            None::<&Notices>,
            |_| published += 1,
            UNHEALTHY,
            now(),
        )
        .await;
        assert_eq!((health, published), (UNHEALTHY, 1));
    }

    #[tokio::test]
    async fn a_refused_notice_still_publishes_and_keeps_the_previous_health() {
        let mut published = 0;
        let notices = Notices {
            refuse: true,
            ..Default::default()
        };
        let health = refresh_once(
            &FakeStore::default(),
            &sample_plan(),
            Some(&notices),
            |_| published += 1,
            UNHEALTHY,
            now(),
        )
        .await;
        assert_eq!((health, published), (UNHEALTHY, 1));
        assert_eq!(*notices.sent.lock().unwrap(), 1);
    }

    #[tokio::test]
    async fn a_delivered_notice_moves_to_the_new_health() {
        let notices = Notices::default();
        let health = refresh_once(
            &FakeStore::default(),
            &sample_plan(),
            Some(&notices),
            |_| {},
            UNHEALTHY,
            now(),
        )
        .await;
        assert_eq!(health, Some(HealthStatus::Healthy));
    }
}
