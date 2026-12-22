use std::env;

use chrono::Utc;
use serde_json::json;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentryConfig {
    pub store_url: String,
    pub public_key: String,
}

impl SentryConfig {
    /// Parses a standard Sentry DSN (`https://<key>@<host>/<project_id>`).
    pub fn parse(dsn: &str) -> Result<Self, String> {
        let trimmed = dsn.trim();
        let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
            ("https", r)
        } else if let Some(r) = trimmed.strip_prefix("http://") {
            ("http", r)
        } else {
            return Err("Sentry DSN must start with https:// or http://".to_string());
        };

        let Some((public_key, host_and_path)) = rest.split_once('@') else {
            return Err("Sentry DSN missing public key before '@'.".to_string());
        };
        if public_key.trim().is_empty() || public_key.contains('/') {
            return Err("Sentry DSN has an invalid public key.".to_string());
        }

        let Some((host, path)) = host_and_path.split_once('/') else {
            return Err("Sentry DSN missing project ID path.".to_string());
        };
        if host.trim().is_empty() {
            return Err("Sentry DSN has an empty host.".to_string());
        }

        let project_id = path.trim_matches('/');
        let project_id = project_id.rsplit('/').next().unwrap_or(project_id);
        if project_id.is_empty() || !project_id.chars().all(|c| c.is_ascii_digit()) {
            return Err("Sentry DSN project ID must be numeric.".to_string());
        }

        Ok(Self {
            store_url: format!("{scheme}://{host}/api/{project_id}/store/"),
            public_key: public_key.trim().to_string(),
        })
    }
}

/// Optional env-gated error reporter. Complete no-op when `SENTRY_DSN` is unset.
#[derive(Clone)]
pub struct ErrorReporter {
    sentry: Option<(SentryConfig, reqwest::Client)>,
}

impl ErrorReporter {
    pub fn from_env() -> Self {
        let raw = env::var("SENTRY_DSN").ok();
        let Some(dsn) = raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            return Self::noop();
        };
        match SentryConfig::parse(dsn) {
            Ok(cfg) => Self {
                sentry: Some((cfg, reqwest::Client::new())),
            },
            Err(err) => {
                tracing::warn!(error = %err, "invalid SENTRY_DSN; error reporter disabled");
                Self::noop()
            }
        }
    }

    pub fn noop() -> Self {
        Self { sentry: None }
    }

    pub fn is_enabled(&self) -> bool {
        self.sentry.is_some()
    }

    /// Fires a non-blocking, PII-free error event when `SENTRY_DSN` is configured.
    pub fn capture_error(&self, code: &str, context: &str) {
        let Some((cfg, client)) = self.sentry.clone() else {
            return;
        };

        let event_id = Uuid::new_v4().simple().to_string();
        let timestamp = Utc::now().to_rfc3339();
        let message = format!("{code}: {context}");
        let auth_header = format!(
            "Sentry sentry_version=7, sentry_client=junto-api/0.1, sentry_key={}",
            cfg.public_key
        );

        tokio::spawn(async move {
            let res = client
                .post(&cfg.store_url)
                .header("X-Sentry-Auth", auth_header)
                .json(&json!({
                    "event_id": event_id,
                    "timestamp": timestamp,
                    "level": "error",
                    "platform": "rust",
                    "server_name": "junto-api",
                    "message": message,
                }))
                .send()
                .await;
            if let Err(err) = res {
                tracing::warn!(error = %err, "failed to send error event to Sentry");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_sentry_dsn_and_rejects_invalid() {
        let cfg = SentryConfig::parse("https://abc123key@o12345.ingest.sentry.io/67890")
            .expect("valid DSN");
        assert_eq!(
            cfg.store_url,
            "https://o12345.ingest.sentry.io/api/67890/store/"
        );
        assert_eq!(cfg.public_key, "abc123key");

        assert!(SentryConfig::parse("not-a-dsn").is_err());
        assert!(SentryConfig::parse("https://missing-key.sentry.io/123").is_err());
        assert!(SentryConfig::parse("https://key@host/not-numeric").is_err());
    }

    #[test]
    fn noop_reporter_is_disabled_and_safe() {
        let reporter = ErrorReporter::noop();
        assert!(!reporter.is_enabled());
        reporter.capture_error("internal_error", "unit test no-op");
    }
}
