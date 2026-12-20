#![forbid(unsafe_code)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use junto_api::auth::{hash_password, SESSION_COOKIE_NAME};
use junto_api::routes::{self, AppState};
use junto_api::security::AuthRateLimiter;
use junto_api::storage::ObjectStorage;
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
async fn exports_enforce_council_role_neutralize_formulas_and_audit() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    let app = routes::router(AppState {
        pool: pool.clone(),
        cookie_secure: false,
        storage: ObjectStorage::local_temp(),
        rate_limiter: AuthRateLimiter::with_limit(100),
    });

    let unique = Uuid::new_v4();
    let pw = "demo-password-1234";
    let pw_hash = hash_password(pw).unwrap();

    let council_email = format!("exp-cn-{unique}@demo.invalid");
    let creative_email = format!("exp-cr-{unique}@demo.invalid");
    let council_id = Uuid::new_v4();

    sqlx::query(
        r#"
        INSERT INTO users (id, email, password_hash, display_name, role)
        VALUES ($1, $2, $3, 'Export Council (fictional)', 'council')
        "#,
    )
    .bind(council_id)
    .bind(&council_email)
    .bind(&pw_hash)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        r#"
        INSERT INTO users (email, password_hash, display_name, role)
        VALUES ($1, $2, 'Export Creative (fictional)', 'creative')
        "#,
    )
    .bind(&creative_email)
    .bind(&pw_hash)
    .execute(&pool)
    .await
    .unwrap();

    let council_cookie = login_user(&app, &council_email, pw).await;
    let creative_cookie = login_user(&app, &creative_email, pw).await;

    // Insert a record with a formula-injection payload in display_name
    let rec_id = Uuid::new_v4();
    let formula_name = format!("=CMD|' /C calc'!A0-{unique}");
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, display_name, legal_name, domain, subsector, practice,
            general_location, followup_mode, followup_channel, intake_source,
            acknowledged_info_use, internal_notes, app_state
        )
        VALUES (
            $1, $2, 'Formula Legal', 'Design', 'Architecture', 'Drafting',
            'Demo Area', 'own_channel', 'formula@demo.invalid', 'self_service',
            true, 'SUPER-SECRET-INTERNAL-NOTE', 'received'
        )
        "#,
    )
    .bind(rec_id)
    .bind(&formula_name)
    .execute(&pool)
    .await
    .unwrap();

    // 1. Non-council receives 403 on both CSV exports
    for path in [
        "/api/v1/council/export/records.csv",
        "/api/v1/council/export/referrals.csv",
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(path)
                    .header(header::COOKIE, &creative_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    }

    // 2. Council receives 200 text/csv with neutralized formula and no internal_notes
    let rec_csv_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/export/records.csv")
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rec_csv_res.status(), StatusCode::OK);
    let ct = rec_csv_res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.starts_with("text/csv"));
    let rec_csv = read_text(rec_csv_res.into_body()).await;
    assert!(rec_csv.contains(&format!("'{formula_name}")));
    assert!(!rec_csv.contains("SUPER-SECRET-INTERNAL-NOTE"));

    let ref_csv_res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/export/referrals.csv")
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ref_csv_res.status(), StatusCode::OK);

    // 3. Both exports recorded in audit_events
    let rec_audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE actor_id = $1 AND action = 'csv_export_records'",
    )
    .bind(council_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(rec_audit, 1);

    let ref_audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE actor_id = $1 AND action = 'csv_export_referrals'",
    )
    .bind(council_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ref_audit, 1);
}

#[tokio::test]
async fn security_headers_present_and_auth_rate_limiter_enforces_429() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    let app = routes::router(AppState {
        pool,
        cookie_secure: false,
        storage: ObjectStorage::local_temp(),
        rate_limiter: AuthRateLimiter::with_limit(2),
    });

    // 1. Security headers present on /api/v1/health
    let health_res = app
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
    assert_eq!(
        health_res
            .headers()
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
    assert_eq!(
        health_res
            .headers()
            .get(header::X_FRAME_OPTIONS)
            .and_then(|v| v.to_str().ok()),
        Some("DENY")
    );
    assert_eq!(
        health_res
            .headers()
            .get(header::REFERRER_POLICY)
            .and_then(|v| v.to_str().ok()),
        Some("strict-origin-when-cross-origin")
    );

    // 2. AuthRateLimiter with limit 2 allows 2 attempts and returns 429 rate_limited on 3rd
    let login_payload = json!({
        "email": "nobody@demo.invalid",
        "password": "wrong-password"
    })
    .to_string();

    for _ in 0..2 {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("x-forwarded-for", "198.51.100.42")
                    .body(Body::from(login_payload.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    let third = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-forwarded-for", "198.51.100.42")
                .body(Body::from(login_payload))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(third.status(), StatusCode::TOO_MANY_REQUESTS);
    let body_text = read_text(third.into_body()).await;
    let body_json: Value = serde_json::from_str(&body_text).unwrap();
    assert_eq!(body_json["code"], "rate_limited");
}
