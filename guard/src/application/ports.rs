//! What the use cases need from the outside world. Adapters implement these.

use crate::domain::difference::PageView;
use crate::domain::health::Health;
use crate::domain::report::ArmCounts;
use chrono::{DateTime, Utc};
use std::future::Future;

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub environment_key: String,
    pub flag: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

#[derive(Debug, thiserror::Error)]
pub enum PortError {
    #[error("event store: {0}")]
    Store(String),
    #[error("feature health webhook: {0}")]
    Notify(String),
}

pub trait ExperimentStore: Send + Sync {
    /// One bulk query: counts and sums per arm.
    fn arm_counts(
        &self,
        window: &Window,
    ) -> impl Future<Output = Result<Vec<ArmCounts>, PortError>> + Send;
    /// One bulk query: every measured page view with its arm and visitor.
    fn page_views(
        &self,
        window: &Window,
    ) -> impl Future<Output = Result<Vec<PageView>, PortError>> + Send;
}

pub trait HealthNotifier: Send + Sync {
    fn notify(
        &self,
        flag: &str,
        environment: &str,
        health: &Health,
    ) -> impl Future<Output = Result<(), PortError>> + Send;
}
