//! HTTP edge: serves the latest report (computed by the background job, never per request) and the results page.

use crate::domain::report::Report;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use std::sync::{Arc, RwLock};

pub type LatestReport = Arc<RwLock<Option<Arc<Report>>>>;

const INDEX: &str = include_str!("../../../site/index.html");
const RENDER_JS: &str = include_str!("../../../site/render.js");
const APP_JS: &str = include_str!("../../../site/app.js");
const LOGO: &[u8] = include_bytes!("../../../site/assets/logo.png");
const LOGO_DARK: &[u8] = include_bytes!("../../../site/assets/logo-dark.png");
const STRIP: &[u8] = include_bytes!("../../../site/assets/strip.webp");
const BAND: &[u8] = include_bytes!("../../../site/assets/band.webp");

pub fn router(latest: LatestReport) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], INDEX) }),
        )
        .route("/render.js", get(|| async { javascript(RENDER_JS) }))
        .route("/app.js", get(|| async { javascript(APP_JS) }))
        .route(
            "/assets/logo.png",
            get(|| async { image("image/png", LOGO) }),
        )
        .route(
            "/assets/logo-dark.png",
            get(|| async { image("image/png", LOGO_DARK) }),
        )
        .route(
            "/assets/strip.webp",
            get(|| async { image("image/webp", STRIP) }),
        )
        .route(
            "/assets/band.webp",
            get(|| async { image("image/webp", BAND) }),
        )
        .route("/results", get(results))
        .route("/healthz", get(|| async { "ok" }))
        .with_state(latest)
}

fn image(kind: &'static str, body: &'static [u8]) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        body,
    )
}

fn javascript(body: &'static str) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        body,
    )
}

async fn results(State(latest): State<LatestReport>) -> Response {
    let current = latest.read().map(|guard| guard.clone()).unwrap_or(None);
    match current {
        Some(report) => (
            [(header::CACHE_CONTROL, "public, max-age=30")],
            Json(report.as_ref()),
        )
            .into_response(),
        None => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "state": "warming_up" })),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::plan::sample_plan;
    use crate::domain::report::assemble;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn get_status(app: Router, uri: &str) -> (StatusCode, String) {
        let res = app
            .oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let body = res.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    fn latest_with_an_empty_report() -> LatestReport {
        let now = "2026-11-27T00:00:00Z".parse().unwrap();
        let report = assemble(&sample_plan(), &[], &[], &[], now);
        Arc::new(RwLock::new(Some(Arc::new(report))))
    }

    #[tokio::test]
    async fn warming_up_until_the_first_report() {
        let (status, body) = get_status(router(LatestReport::default()), "/results").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert!(body.contains("warming_up"));
    }

    #[tokio::test]
    async fn serves_the_latest_report() {
        let latest = latest_with_an_empty_report();
        let (status, body) = get_status(router(latest), "/results").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains(r#""flag":"ssr_first_screen""#));
    }

    #[tokio::test]
    async fn results_carry_the_guardrail_and_the_guard_verdict() {
        let latest = latest_with_an_empty_report();
        let (_, body) = get_status(router(latest), "/results").await;
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(json["guardrail_p75_regression_ms"], 500.0);
        // No exposures yet: the split check waits, so the verdict is healthy with no reasons.
        assert_eq!(
            json["health"],
            serde_json::json!({ "status": "healthy", "reasons": [] })
        );
    }

    #[tokio::test]
    async fn serves_the_results_page() {
        let (status, body) = get_status(router(LatestReport::default()), "/").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("<title>"));
    }
}
