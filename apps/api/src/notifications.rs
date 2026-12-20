use std::env;

use serde_json::json;

#[derive(Clone)]
pub enum NotificationClient {
    Noop,
    Resend {
        api_key: String,
        from_email: String,
        client: reqwest::Client,
    },
    Semaphore {
        api_key: String,
        sender_name: String,
        client: reqwest::Client,
    },
    Failing {
        error_message: String,
    },
}

impl NotificationClient {
    /// Builds a notifier from environment variables. Defaults to `Noop` in dev/CI
    /// so no external network requests are ever made unless explicitly enabled.
    pub fn from_env() -> Self {
        let mode = env::var("NOTIFIER_MODE")
            .unwrap_or_else(|_| "noop".to_string())
            .trim()
            .to_ascii_lowercase();

        match mode.as_str() {
            "resend" => {
                let api_key = env::var("RESEND_API_KEY").unwrap_or_default();
                let from_email = env::var("RESEND_FROM_EMAIL").unwrap_or_default();
                if !api_key.trim().is_empty() && !from_email.trim().is_empty() {
                    return Self::Resend {
                        api_key: api_key.trim().to_string(),
                        from_email: from_email.trim().to_string(),
                        client: reqwest::Client::new(),
                    };
                }
                tracing::warn!("NOTIFIER_MODE=resend missing credentials; falling back to noop");
                Self::Noop
            }
            "semaphore" => {
                let api_key = env::var("SEMAPHORE_API_KEY").unwrap_or_default();
                let sender_name = env::var("SEMAPHORE_SENDER_NAME")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "JUNTO".to_string());
                if !api_key.trim().is_empty() {
                    return Self::Semaphore {
                        api_key: api_key.trim().to_string(),
                        sender_name,
                        client: reqwest::Client::new(),
                    };
                }
                tracing::warn!("NOTIFIER_MODE=semaphore missing API key; falling back to noop");
                Self::Noop
            }
            _ => Self::Noop,
        }
    }

    pub fn failing(message: impl Into<String>) -> Self {
        Self::Failing {
            error_message: message.into(),
        }
    }

    pub async fn send_email(&self, to: &str, subject: &str, text: &str) -> Result<(), String> {
        match self {
            Self::Noop => {
                tracing::debug!(to = %to, subject = %subject, "noop email notification");
                Ok(())
            }
            Self::Failing { error_message } => Err(error_message.clone()),
            Self::Resend {
                api_key,
                from_email,
                client,
            } => {
                let resp = client
                    .post("https://api.resend.com/emails")
                    .bearer_auth(api_key)
                    .json(&json!({
                        "from": from_email,
                        "to": [to],
                        "subject": subject,
                        "text": text
                    }))
                    .send()
                    .await
                    .map_err(|e| format!("resend request failed: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("resend returned HTTP {}", resp.status()));
                }
                Ok(())
            }
            Self::Semaphore { .. } => {
                tracing::debug!(to = %to, "semaphore client skipping email job");
                Ok(())
            }
        }
    }

    pub async fn send_sms(&self, number: &str, message: &str) -> Result<(), String> {
        match self {
            Self::Noop => {
                tracing::debug!(number = %number, "noop sms notification");
                Ok(())
            }
            Self::Failing { error_message } => Err(error_message.clone()),
            Self::Semaphore {
                api_key,
                sender_name,
                client,
            } => {
                let resp = client
                    .post("https://api.semaphore.co/api/v4/messages")
                    .json(&json!({
                        "apikey": api_key,
                        "number": number,
                        "message": message,
                        "sendername": sender_name
                    }))
                    .send()
                    .await
                    .map_err(|e| format!("semaphore request failed: {e}"))?;
                if !resp.status().is_success() {
                    return Err(format!("semaphore returned HTTP {}", resp.status()));
                }
                Ok(())
            }
            Self::Resend { .. } => {
                tracing::debug!(number = %number, "resend client skipping sms job");
                Ok(())
            }
        }
    }
}
