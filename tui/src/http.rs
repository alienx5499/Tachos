//! Reads GET /results from a running guard.

use crate::core::report::Report;
use crate::port::{FetchError, ReportSource};
use reqwest::StatusCode;
use reqwest::blocking::Client;
use std::time::Duration;

pub struct HttpSource {
    client: Client,
    base: String,
    results: String,
}

impl HttpSource {
    pub fn new(base: &str) -> Result<Self, String> {
        // reqwest is built without a bundled crypto provider; ring is the smaller one
        let _ = rustls::crypto::ring::default_provider().install_default();
        let base = base.trim_end_matches('/').to_string();
        if !(base.starts_with("http://") || base.starts_with("https://")) {
            return Err(format!(
                "--url must start with http:// or https://, got {base}"
            ));
        }
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(5))
            .user_agent(concat!("tachos/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            results: format!("{base}/results"),
            base,
        })
    }
}

impl ReportSource for HttpSource {
    fn fetch(&self) -> Result<Report, FetchError> {
        let res = self
            .client
            .get(&self.results)
            .send()
            .map_err(|e| FetchError::Unreachable(root_cause(&e)))?;
        match res.status() {
            StatusCode::OK => {}
            StatusCode::SERVICE_UNAVAILABLE => return Err(FetchError::WarmingUp),
            s => return Err(FetchError::Bad(format!("HTTP {s}"))),
        }
        let body = res
            .text()
            .map_err(|e| FetchError::Unreachable(root_cause(&e)))?;
        Report::from_json(&body).map_err(|e| FetchError::Bad(e.to_string()))
    }

    fn origin(&self) -> &str {
        &self.base
    }
}

/// The innermost error says what actually went wrong ("Connection refused"), not "error sending request".
fn root_cause(e: &(dyn std::error::Error + 'static)) -> String {
    let mut cur = e;
    while let Some(next) = cur.source() {
        cur = next;
    }
    cur.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_urls_without_a_scheme() {
        assert!(HttpSource::new("localhost:18180").is_err());
        assert_eq!(
            HttpSource::new("http://localhost:18180/").unwrap().origin(),
            "http://localhost:18180"
        );
    }

    #[test]
    fn unreachable_guard_is_reported_as_such() {
        // port 9 (discard) is closed on a normal machine
        let err = HttpSource::new("http://127.0.0.1:9")
            .unwrap()
            .fetch()
            .unwrap_err();
        assert!(matches!(err, FetchError::Unreachable(_)), "{err:?}");
    }
}
