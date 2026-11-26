//! Posts to a Flagsmith Feature Health "Webhook" provider URL (the URL itself is the secret).

use crate::application::ports::{HealthNotifier, PortError};
use crate::domain::health::{Health, HealthStatus};
use serde_json::{Value, json};

pub struct FeatureHealthWebhook {
    client: reqwest::Client,
    url: String,
    results_url: String,
}

impl FeatureHealthWebhook {
    pub fn new(client: reqwest::Client, url: String, results_url: String) -> Self {
        Self {
            client,
            url,
            results_url,
        }
    }
}

pub fn payload(flag: &str, environment: &str, health: &Health, results_url: &str) -> Value {
    let status = match health.status {
        HealthStatus::Healthy => "healthy",
        HealthStatus::Unhealthy => "unhealthy",
    };
    let text_blocks: Vec<Value> = health
        .reasons
        .iter()
        .map(|r| json!({ "title": "Tachos guard", "text": r }))
        .collect();
    json!({
        "feature": flag,
        "environment": environment,
        "status": status,
        "reason": { "text_blocks": text_blocks, "url_blocks": [{ "title": "Results", "url": results_url }] },
    })
}

impl HealthNotifier for FeatureHealthWebhook {
    async fn notify(
        &self,
        flag: &str,
        environment: &str,
        health: &Health,
    ) -> Result<(), PortError> {
        let response = self
            .client
            .post(&self.url)
            .json(&payload(flag, environment, health, &self.results_url))
            .send()
            .await
            .map_err(|e| PortError::Notify(e.to_string()))?;
        if response.status().is_success() {
            return Ok(());
        }
        Err(PortError::Notify(format!("status {}", response.status())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn unhealthy() -> Health {
        Health {
            status: HealthStatus::Unhealthy,
            reasons: vec!["One arm loses more measurements".into()],
        }
    }

    #[tokio::test]
    async fn posts_the_documented_payload() {
        let server = MockServer::start().await;
        let expected = payload("f", "production", &unhealthy(), "https://r");
        assert_eq!(expected["status"], "unhealthy");
        assert_eq!(
            expected["reason"]["text_blocks"][0]["text"],
            "One arm loses more measurements"
        );
        Mock::given(method("POST"))
            .and(path("/hook"))
            .and(body_json(&expected))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;
        let hook = FeatureHealthWebhook::new(
            reqwest::Client::new(),
            format!("{}/hook", server.uri()),
            "https://r".into(),
        );
        hook.notify("f", "production", &unhealthy()).await.unwrap();
    }

    #[tokio::test]
    async fn surfaces_a_refusal() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;
        let hook =
            FeatureHealthWebhook::new(reqwest::Client::new(), server.uri(), "https://r".into());
        assert!(hook.notify("f", "e", &unhealthy()).await.is_err());
    }
}
