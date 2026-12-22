use std::collections::{HashMap, VecDeque};
use std::env;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::header::{self, HeaderName};
use axum::http::{HeaderMap, HeaderValue, Method};
use axum::middleware::Next;
use axum::response::Response;

use crate::error::ApiError;
use crate::routes::AppState;

const DEFAULT_AUTH_RATE_LIMIT_PER_MIN: usize = 30;
const WINDOW: Duration = Duration::from_secs(60);

/// Applies baseline HTTP security headers to all API responses.
pub async fn security_headers_middleware(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'self'; object-src 'none'; frame-ancestors 'none'"),
    );
    res
}

/// Rejects mutating requests carrying a cross-origin `Origin` header.
pub async fn origin_csrf_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if matches!(
        req.method(),
        &Method::POST | &Method::PATCH | &Method::PUT | &Method::DELETE
    ) {
        if let Some(origin) = req.headers().get(header::ORIGIN) {
            let allowed = origin
                .to_str()
                .map(|value| value == state.allowed_origin)
                .unwrap_or(false);
            if !allowed {
                return Err(ApiError::Forbidden(
                    "Cross-origin request rejected.".to_string(),
                ));
            }
        }
    }
    Ok(next.run(req).await)
}

/// Sliding-window per-client rate limiter for authentication endpoints.
#[derive(Clone)]
pub struct AuthRateLimiter {
    max_per_minute: usize,
    buckets: Arc<Mutex<HashMap<String, VecDeque<Instant>>>>,
}

impl AuthRateLimiter {
    pub fn from_env() -> Self {
        let limit = env::var("AUTH_RATE_LIMIT_PER_MIN")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(DEFAULT_AUTH_RATE_LIMIT_PER_MIN);
        Self::with_limit(limit)
    }

    pub fn with_limit(max_per_minute: usize) -> Self {
        Self {
            max_per_minute: max_per_minute.max(1),
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Returns `true` if the request is allowed, or `false` if the client exceeded the limit.
    pub fn check(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut guard = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let entry = guard.entry(key.to_string()).or_default();

        while let Some(&oldest) = entry.front() {
            if now.duration_since(oldest) >= WINDOW {
                entry.pop_front();
            } else {
                break;
            }
        }

        if entry.len() >= self.max_per_minute {
            return false;
        }
        entry.push_back(now);
        true
    }
}

/// Extracts a client identifier from proxy headers (`X-Forwarded-For`, `X-Real-IP`) or `"local"`.
pub fn client_key(headers: &HeaderMap) -> String {
    if let Some(forwarded) = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|raw| raw.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return forwarded.to_string();
    }
    if let Some(real_ip) = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return real_ip.to_string();
    }
    "local".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limiter_blocks_after_configured_limit() {
        let limiter = AuthRateLimiter::with_limit(2);
        assert!(limiter.check("203.0.113.10"));
        assert!(limiter.check("203.0.113.10"));
        assert!(!limiter.check("203.0.113.10"));
        assert!(limiter.check("203.0.113.11"));
    }
}
