#![forbid(unsafe_code)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use junto_api::auth::{hash_password, SESSION_COOKIE_NAME};
use junto_api::routes::{self, AppState};
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

async fn setup_test_pool() -> Option<PgPool> {
    let database_url = std::env::var("DATABASE_URL").ok()?;
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("failed to connect to test Postgres");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("failed to run migrations");
    Some(pool)
}

fn extract_session_cookie(headers: &axum::http::HeaderMap) -> Option<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|raw| raw.starts_with(&format!("{SESSION_COOKIE_NAME}=")))
        .and_then(|raw| raw.split(';').next())
        .map(ToString::to_string)
}

async fn read_text(body: Body) -> String {
    let bytes = body.collect().await.expect("collect body").to_bytes();
    String::from_utf8(bytes.to_vec()).expect("valid utf8")
}

async fn read_json(body: Body) -> Value {
    let text = read_text(body).await;
    serde_json::from_str(&text).expect("valid json")
}

async fn login_user(app: &axum::Router, email: &str, pw: &str) -> String {
    let body = json!({ "email": email, "password": pw }).to_string();
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    extract_session_cookie(res.headers()).expect("session cookie")
}

#[tokio::test]
async fn metrics_exposition_and_optional_bearer_auth() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    // 1. Open /metrics when metrics_bearer_token is None
    let open_app = routes::router(AppState::new_for_test(pool.clone()));

    let health_res = open_app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health_res.status(), StatusCode::OK);

    let metrics_res = open_app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(metrics_res.status(), StatusCode::OK);
    let body = read_text(metrics_res.into_body()).await;
    assert!(body.contains("junto_http_requests_total"));
    assert!(body.contains("junto_jobs_total{state=\"dead_letter\"}"));

    // 2. Bearer-protected /metrics when metrics_bearer_token is set
    let mut guarded_state = AppState::new_for_test(pool);
    guarded_state.metrics_bearer_token = Some("secret-metrics-token".to_string());
    let guarded_app = routes::router(guarded_state);

    let unauth_res = guarded_app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_res.status(), StatusCode::UNAUTHORIZED);

    let auth_res = guarded_app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/metrics")
                .header(header::AUTHORIZATION, "Bearer secret-metrics-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(auth_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn council_dead_letter_job_retry_enforces_role_and_state() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    let app = routes::router(AppState::new_for_test(pool.clone()));

    let unique = Uuid::new_v4();
    let pw = "demo-password-1234";
    let pw_hash = hash_password(pw).unwrap();

    let creative_email = format!("obs-cr-{unique}@demo.invalid");
    let council_email = format!("obs-cn-{unique}@demo.invalid");
    let council_id = Uuid::new_v4();

    sqlx::query(
        r#"
        INSERT INTO users (email, password_hash, display_name, role)
        VALUES ($1, $2, 'Retry Creative (fictional)', 'creative')
        "#,
    )
    .bind(&creative_email)
    .bind(&pw_hash)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        r#"
        INSERT INTO users (id, email, password_hash, display_name, role)
        VALUES ($1, $2, $3, 'Retry Council (fictional)', 'council')
        "#,
    )
    .bind(council_id)
    .bind(&council_email)
    .bind(&pw_hash)
    .execute(&pool)
    .await
    .unwrap();

    let creative_cookie = login_user(&app, &creative_email, pw).await;
    let council_cookie = login_user(&app, &council_email, pw).await;

    let dead_job_id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO jobs (kind, payload, state, attempts, max_attempts, last_error, completed_at)
        VALUES ('send_email', $1, 'dead_letter', 5, 5, 'provider timeout', now())
        RETURNING id
        "#,
    )
    .bind(json!({ "to": "dead@demo.invalid", "subject": "Retry", "text": "Body" }))
    .fetch_one(&pool)
    .await
    .unwrap();

    let ok_job_id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO jobs (kind, payload, state, attempts, max_attempts, completed_at)
        VALUES ('send_email', $1, 'succeeded', 1, 5, now())
        RETURNING id
        "#,
    )
    .bind(json!({ "to": "ok@demo.invalid", "subject": "Done", "text": "Body" }))
    .fetch_one(&pool)
    .await
    .unwrap();

    // 1. Creative gets 403
    let forbidden = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/jobs/{dead_job_id}/retry"))
                .header(header::COOKIE, &creative_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    // 2. Retrying a succeeded job returns 409
    let conflict = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/jobs/{ok_job_id}/retry"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(conflict.status(), StatusCode::CONFLICT);

    // 3. Retrying a dead_letter job resets to queued with attempts = 0 and logs job_retried
    let retried = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/jobs/{dead_job_id}/retry"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(retried.status(), StatusCode::OK);
    let retried_json = read_json(retried.into_body()).await;
    assert_eq!(retried_json["state"], "queued");
    assert_eq!(retried_json["attempts"], 0);

    let audit_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE actor_id = $1 AND action = 'job_retried'",
    )
    .bind(council_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit_count, 1);
}
