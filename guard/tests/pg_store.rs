//! Runs the real SQL against a Postgres holding a copy of Flagsmith's event table.
//! Set TACHOS_TEST_DATABASE_URL (the fixture table is created if missing). Rows here are test data.

use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use tachos_guard::adapters::postgres;
use tachos_guard::application::ports::{ExperimentStore, Window};
use tachos_guard::domain::quantile::{Q75, arm_p75s, p75_interval, rank_fractions};
use tachos_guard::domain::report::P75;

fn database_url() -> String {
    std::env::var("TACHOS_TEST_DATABASE_URL")
        .expect("set TACHOS_TEST_DATABASE_URL to run the store tests")
}

struct Event<'a> {
    event: &'a str,
    flag: Option<&'a str>,
    at: DateTime<Utc>,
    who: &'a str,
    value: Option<&'a str>,
    meta: &'a str,
}

async fn insert(pool: &PgPool, env: &str, e: Event<'_>) {
    sqlx::query("INSERT INTO experimentation_sdkexperimentationevent (environment_key, event, feature_name, \"timestamp\", identifier, value, metadata) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(env).bind(e.event).bind(e.flag).bind(e.at).bind(e.who).bind(e.value).bind(e.meta)
        .execute(pool).await.unwrap();
}

fn ev<'a>(
    event: &'a str,
    flag: Option<&'a str>,
    at: DateTime<Utc>,
    who: &'a str,
    value: Option<&'a str>,
    meta: &'a str,
) -> Event<'a> {
    Event {
        event,
        flag,
        at,
        who,
        value,
        meta,
    }
}

/// 60 control visitors at 2000..2590 ms; 60 ssr visitors at 1500..2090 ms, 10 of whose views lost their LCP.
async fn seed(pool: &PgPool, env: &str, t0: DateTime<Utc>) {
    for (variant, base, lost) in [("control", 2000, 0), ("ssr", 1500, 10)] {
        for i in 0..60 {
            let who = format!("{variant}-{i}");
            let pv = format!("pv-{who}");
            let at = t0 + Duration::seconds(i);
            let meta = format!(r#"{{"pv":"{pv}","flag":"f","variant":"{variant}"}}"#);
            insert(pool, env, ev("page_view", None, at, &who, Some("1"), &meta)).await;
            if i < lost {
                continue;
            }
            let later = at + Duration::seconds(5);
            insert(
                pool,
                env,
                ev(
                    "$flag_exposure",
                    Some("f"),
                    later,
                    &who,
                    Some(variant),
                    &meta,
                ),
            )
            .await;
            let lcp = (base + i * 10).to_string();
            // Sent twice: the second is a redelivery and must not count.
            for _ in 0..2 {
                insert(
                    pool,
                    env,
                    ev("lcp_ms", None, later, &who, Some(&lcp), &meta),
                )
                .await;
            }
        }
    }
    // Quarantined: exposed to both variants.
    insert(
        pool,
        env,
        ev(
            "$flag_exposure",
            Some("f"),
            t0,
            "both",
            Some("control"),
            "{}",
        ),
    )
    .await;
    insert(
        pool,
        env,
        ev("$flag_exposure", Some("f"), t0, "both", Some("ssr"), "{}"),
    )
    .await;
    insert(
        pool,
        env,
        ev(
            "lcp_ms",
            None,
            t0 + Duration::seconds(1),
            "both",
            Some("100"),
            r#"{"pv":"x"}"#,
        ),
    )
    .await;
    // Measured before exposure, and a non-number: neither counts.
    insert(
        pool,
        env,
        ev(
            "lcp_ms",
            None,
            t0 - Duration::seconds(10),
            "control-1",
            Some("1"),
            r#"{"pv":"early"}"#,
        ),
    )
    .await;
    insert(
        pool,
        env,
        ev(
            "lcp_ms",
            None,
            t0 + Duration::seconds(30),
            "control-2",
            Some("NaN"),
            r#"{"pv":"nan"}"#,
        ),
    )
    .await;
}

#[tokio::test]
async fn counts_and_p75_follow_flagsmith_rules() {
    let url = database_url();
    let pool = PgPool::connect(&url).await.unwrap();
    sqlx::raw_sql(include_str!("fixtures/events_table.sql"))
        .execute(&pool)
        .await
        .unwrap();
    let env = format!("test-{}", Utc::now().timestamp_nanos_opt().unwrap());
    let t0: DateTime<Utc> = "2026-11-26T04:00:00Z".parse().unwrap();
    seed(&pool, &env, t0).await;

    let store = postgres::connect(&url).await.unwrap();
    assert!(store.missing_columns().await.unwrap().is_empty());
    let w = Window {
        environment_key: env.clone(),
        flag: "f".into(),
        start: t0 - Duration::hours(1),
        end: t0 + Duration::hours(1),
    };
    let counts = store.arm_counts(&w).await.unwrap();

    let control = counts.iter().find(|c| c.variant == "control").unwrap();
    let ssr = counts.iter().find(|c| c.variant == "ssr").unwrap();
    assert_eq!(
        (
            control.exposed,
            control.page_views,
            control.measured_views,
            control.lcp_n
        ),
        (60, 60, 60, 60)
    );
    assert_eq!(
        (ssr.exposed, ssr.page_views, ssr.measured_views, ssr.lcp_n),
        (50, 60, 50, 50)
    );
    assert_eq!(
        control.lcp_sum,
        (0..60).map(|i| 2000.0 + i as f64 * 10.0).sum::<f64>()
    );

    let views = store.page_views(&w).await.unwrap();
    let p75s = arm_p75s(&views);
    // 60 values 2000..2590: rank 45 -> 2440; interval ranks floor(45 - 6.57) = 38 and ceil(45 + 6.57) = 52 -> 2370 and 2510.
    assert_eq!(
        p75s[0],
        (
            "control".to_string(),
            P75 {
                low: 2370.0,
                p75: 2440.0,
                high: 2510.0
            }
        )
    );
    // One row per measured page view: redelivered, quarantined, early and non-number LCPs are all left out.
    assert_eq!(views.len(), 110);
    let first = views.iter().find(|v| v.visitor == "control-0").unwrap();
    assert_eq!((first.variant.as_str(), first.ms), ("control", 2000.0));
    assert!(views.iter().all(|v| v.visitor.starts_with(&v.variant)));

    sqlx::query("DELETE FROM experimentation_sdkexperimentationevent WHERE environment_key = $1")
        .bind(&env)
        .execute(&pool)
        .await
        .unwrap();
}

/// The guard computes each arm's p75 and interval itself; they must equal what `percentile_disc` returns
/// for the same rank fractions, so a SQL cross-check of `/results` agrees. Read-only: no table is touched.
#[tokio::test]
async fn p75_interval_matches_postgres_percentile_disc() {
    let pool = PgPool::connect(&database_url()).await.unwrap();
    for n in 2..=400usize {
        // Many ties, out of order, like real millisecond LCPs.
        let values: Vec<f64> = (0..n).map(|i| ((i * 7919) % 97) as f64 * 10.0).collect();
        let r = rank_fractions(n as u64, Q75).unwrap();
        let sql: Vec<f64> = sqlx::query_scalar(
            "SELECT percentile_disc(ARRAY[$2, $3, $4]::float8[]) WITHIN GROUP (ORDER BY x) FROM unnest($1::float8[]) x",
        )
        .bind(&values)
        .bind(r.low)
        .bind(r.mid)
        .bind(r.high)
        .fetch_one(&pool)
        .await
        .unwrap();
        let ours = p75_interval(&mut values.clone()).unwrap();
        assert_eq!(vec![ours.low, ours.p75, ours.high], sql, "n = {n}");
    }
}
