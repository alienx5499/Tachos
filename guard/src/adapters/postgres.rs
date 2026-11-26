//! Reads Flagsmith's own event table (Postgres warehouse mode) with a read-only role.

use crate::application::ports::{ExperimentStore, PortError, Window};
use crate::domain::difference::PageView;
use crate::domain::report::ArmCounts;
use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgRow};

// Each statistics query is the shared CTEs followed by its body, joined at compile time.
const COUNTS: &str = concat!(
    include_str!("../../sql/arms.sql"),
    include_str!("../../sql/counts.sql")
);
const VIEWS: &str = concat!(
    include_str!("../../sql/arms.sql"),
    include_str!("../../sql/views.sql")
);
const REQUIRED_COLUMNS: [&str; 6] = [
    "environment_key",
    "event",
    "feature_name",
    "timestamp",
    "identifier",
    "value",
];

pub struct PgStore {
    pool: PgPool,
}

pub async fn connect(url: &str) -> Result<PgStore, PortError> {
    // Queries run about once a minute, and after bulk inserts the generic plan misjudges row
    // counts badly (325 ms vs 27 ms measured, seconds while stats are stale). Plan each run fresh.
    let options = url
        .parse::<PgConnectOptions>()
        .map_err(store_err)?
        .options([("plan_cache_mode", "force_custom_plan")]);
    let pool = PgPoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await
        .map_err(store_err)?;
    Ok(PgStore { pool })
}

impl PgStore {
    /// Runs one statistics query bound to the window.
    async fn fetch<T>(&self, sql: &'static str, w: &Window) -> Result<Vec<T>, PortError>
    where
        T: for<'r> sqlx::FromRow<'r, PgRow> + Send + Unpin,
    {
        sqlx::query_as(sql)
            .bind(&w.environment_key)
            .bind(&w.flag)
            .bind(w.start)
            .bind(w.end)
            .fetch_all(&self.pool)
            .await
            .map_err(store_err)
    }

    /// Flagsmith's event schema is not a public contract; stop at start-up if it moved.
    pub async fn missing_columns(&self) -> Result<Vec<String>, PortError> {
        let present: Vec<String> = sqlx::query_scalar(
            "SELECT column_name::text FROM information_schema.columns WHERE table_name = 'experimentation_sdkexperimentationevent'",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(store_err)?;
        Ok(REQUIRED_COLUMNS
            .iter()
            .filter(|c| !present.iter().any(|p| p == *c))
            .map(|c| c.to_string())
            .collect())
    }
}

impl ExperimentStore for PgStore {
    async fn arm_counts(&self, w: &Window) -> Result<Vec<ArmCounts>, PortError> {
        let rows: Vec<(String, i64, i64, i64, i64, f64)> = self.fetch(COUNTS, w).await?;
        Ok(rows
            .into_iter()
            .map(
                |(variant, exposed, page_views, measured_views, lcp_n, lcp_sum)| ArmCounts {
                    variant,
                    exposed: exposed as u64,
                    page_views: page_views as u64,
                    measured_views: measured_views as u64,
                    lcp_n: lcp_n as u64,
                    lcp_sum,
                },
            )
            .collect())
    }

    async fn page_views(&self, w: &Window) -> Result<Vec<PageView>, PortError> {
        let rows: Vec<(String, String, f64)> = self.fetch(VIEWS, w).await?;
        Ok(rows
            .into_iter()
            .map(|(variant, visitor, ms)| PageView {
                variant,
                visitor,
                ms,
            })
            .collect())
    }
}

fn store_err(e: sqlx::Error) -> PortError {
    PortError::Store(e.to_string())
}
