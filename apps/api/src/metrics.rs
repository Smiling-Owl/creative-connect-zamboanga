use std::fmt::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::ApiError;
use crate::routes::AppState;

/// Pure-std atomic counters for Prometheus scraping.
#[derive(Debug, Default)]
pub struct MetricsRegistry {
    pub http_requests_total: AtomicU64,
    pub http_responses_2xx_total: AtomicU64,
    pub http_responses_4xx_total: AtomicU64,
    pub http_responses_5xx_total: AtomicU64,
}

impl MetricsRegistry {
    pub fn new_arc() -> Arc<Self> {
        Arc::new(Self::default())
    }
}

/// Increments HTTP request and status-class response counters on every non-`/metrics` request.
pub async fn metrics_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    if req.uri().path() == "/metrics" {
        return next.run(req).await;
    }

    state
        .metrics
        .http_requests_total
        .fetch_add(1, Ordering::Relaxed);

    let res = next.run(req).await;
    let code = res.status().as_u16();
    if (200..300).contains(&code) {
        state
            .metrics
            .http_responses_2xx_total
            .fetch_add(1, Ordering::Relaxed);
    } else if (400..500).contains(&code) {
        state
            .metrics
            .http_responses_4xx_total
            .fetch_add(1, Ordering::Relaxed);
    } else if code >= 500 {
        state
            .metrics
            .http_responses_5xx_total
            .fetch_add(1, Ordering::Relaxed);
    }

    res
}

#[derive(sqlx::FromRow)]
struct JobCountRow {
    state: String,
    count: i64,
}

/// Prometheus text exposition endpoint (`GET /metrics`).
/// Optionally gated by `METRICS_BEARER_TOKEN` (`Authorization: Bearer <token>`).
pub async fn get_metrics(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(ref expected) = state.metrics_bearer_token {
        let provided = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|raw| raw.strip_prefix("Bearer "))
            .map(str::trim);
        if provided != Some(expected.as_str()) {
            return Err(ApiError::Unauthorized);
        }
    }

    let job_rows = sqlx::query_as::<_, JobCountRow>(
        "SELECT state, count(*)::bigint AS count FROM jobs GROUP BY state",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut queued = 0i64;
    let mut running = 0i64;
    let mut succeeded = 0i64;
    let mut dead_letter = 0i64;
    for row in job_rows {
        match row.state.as_str() {
            "queued" => queued = row.count,
            "running" => running = row.count,
            "succeeded" => succeeded = row.count,
            "dead_letter" => dead_letter = row.count,
            _ => {}
        }
    }

    let req_total = state.metrics.http_requests_total.load(Ordering::Relaxed);
    let res_2xx = state
        .metrics
        .http_responses_2xx_total
        .load(Ordering::Relaxed);
    let res_4xx = state
        .metrics
        .http_responses_4xx_total
        .load(Ordering::Relaxed);
    let res_5xx = state
        .metrics
        .http_responses_5xx_total
        .load(Ordering::Relaxed);
    let pool_size = state.pool.size();
    let pool_idle = state.pool.num_idle();

    let mut body = String::new();
    let _ = writeln!(
        body,
        "# HELP junto_http_requests_total Total HTTP requests handled."
    );
    let _ = writeln!(body, "# TYPE junto_http_requests_total counter");
    let _ = writeln!(body, "junto_http_requests_total {req_total}");

    let _ = writeln!(
        body,
        "# HELP junto_http_responses_total HTTP responses by status class."
    );
    let _ = writeln!(body, "# TYPE junto_http_responses_total counter");
    let _ = writeln!(
        body,
        "junto_http_responses_total{{status_class=\"2xx\"}} {res_2xx}"
    );
    let _ = writeln!(
        body,
        "junto_http_responses_total{{status_class=\"4xx\"}} {res_4xx}"
    );
    let _ = writeln!(
        body,
        "junto_http_responses_total{{status_class=\"5xx\"}} {res_5xx}"
    );

    let _ = writeln!(
        body,
        "# HELP junto_db_pool_connections Current SQLx pool connections."
    );
    let _ = writeln!(body, "# TYPE junto_db_pool_connections gauge");
    let _ = writeln!(body, "junto_db_pool_connections {pool_size}");

    let _ = writeln!(
        body,
        "# HELP junto_db_pool_idle Idle SQLx pool connections."
    );
    let _ = writeln!(body, "# TYPE junto_db_pool_idle gauge");
    let _ = writeln!(body, "junto_db_pool_idle {pool_idle}");

    let _ = writeln!(
        body,
        "# HELP junto_jobs_total Background jobs grouped by state."
    );
    let _ = writeln!(body, "# TYPE junto_jobs_total gauge");
    let _ = writeln!(body, "junto_jobs_total{{state=\"queued\"}} {queued}");
    let _ = writeln!(body, "junto_jobs_total{{state=\"running\"}} {running}");
    let _ = writeln!(body, "junto_jobs_total{{state=\"succeeded\"}} {succeeded}");
    let _ = writeln!(
        body,
        "junto_jobs_total{{state=\"dead_letter\"}} {dead_letter}"
    );

    Ok((
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
        )],
        body,
    )
        .into_response())
}
