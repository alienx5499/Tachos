//! Command: decide health and tell Flagsmith when it changes. Returns the state now in force.

use super::ports::{HealthNotifier, PortError};
use crate::domain::health::{HealthStatus, needs_notice};
use crate::domain::plan::Plan;
use crate::domain::report::Report;

pub async fn evaluate_health(
    report: &Report,
    plan: &Plan,
    previous: Option<HealthStatus>,
    notifier: &impl HealthNotifier,
) -> Result<HealthStatus, PortError> {
    // The report already carries the verdict, decided once from the same plan.
    let health = &report.health;
    if !needs_notice(previous, health.status) {
        return Ok(health.status);
    }
    notifier
        .notify(&plan.flag, &plan.environment_label, health)
        .await?;
    Ok(health.status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::health::Health;
    use crate::domain::plan::sample_plan;
    use crate::domain::report::assemble;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<Health>>);

    impl HealthNotifier for Recorder {
        async fn notify(&self, _f: &str, _e: &str, health: &Health) -> Result<(), PortError> {
            self.0.lock().unwrap().push(health.clone());
            Ok(())
        }
    }

    #[tokio::test]
    async fn posts_once_then_stays_quiet_while_unchanged() {
        let plan = sample_plan();
        let report = assemble(
            &plan,
            &[],
            &[],
            &[],
            "2026-11-27T00:00:00Z".parse().unwrap(),
        );
        let recorder = Recorder::default();
        let first = evaluate_health(&report, &plan, None, &recorder)
            .await
            .unwrap();
        let second = evaluate_health(&report, &plan, Some(first), &recorder)
            .await
            .unwrap();
        assert_eq!(
            (first, second),
            (HealthStatus::Healthy, HealthStatus::Healthy)
        );
        assert_eq!(recorder.0.lock().unwrap().len(), 1);
    }
}
