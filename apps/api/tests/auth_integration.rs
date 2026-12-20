#![forbid(unsafe_code)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use junto_api::auth::{hash_password, hash_token, SESSION_COOKIE_NAME};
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

async fn read_json(body: Body) -> Value {
    let bytes = body.collect().await.expect("collect body").to_bytes();
    serde_json::from_slice(&bytes).expect("valid json")
}

#[tokio::test]
async fn signup_login_me_sessions_revoke_and_logout_flow() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    let app = routes::router(AppState {
        pool: pool.clone(),
        cookie_secure: false,
        storage: ObjectStorage::local_temp(),
        rate_limiter: AuthRateLimiter::with_limit(1000),
    });

    let unique = Uuid::new_v4();
    let email = format!("creative-{unique}@demo.invalid");
    let password = "demo-password-1234";

    // 1. Signup -> 201 + HttpOnly cookie
    let signup_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/signup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": email,
                        "password": password,
                        "displayName": "Test Creative (fictional)"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(signup_res.status(), StatusCode::CREATED);
    let set_cookie_raw = signup_res
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(set_cookie_raw.contains("HttpOnly"));
    assert!(set_cookie_raw.contains("SameSite=Lax"));
    let cookie_1 = extract_session_cookie(signup_res.headers()).expect("session cookie set");
    let signup_body = read_json(signup_res.into_body()).await;
    assert_eq!(signup_body["role"], "creative");
    assert_eq!(signup_body["email"], email);

    // 2. Duplicate signup -> 409
    let dup_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/signup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": email,
                        "password": password,
                        "displayName": "Duplicate"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_res.status(), StatusCode::CONFLICT);

    // 3. Invalid signup -> 400
    let bad_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/signup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": "not-an-email",
                        "password": "short",
                        "displayName": ""
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_res.status(), StatusCode::BAD_REQUEST);

    // 4. GET /me with cookie -> 200; without cookie -> 401
    let me_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &cookie_1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_ok.status(), StatusCode::OK);

    let me_unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_unauth.status(), StatusCode::UNAUTHORIZED);

    // 5. Login with bad password -> 401; good password -> 200 (second session)
    let login_bad = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": email,
                        "password": "wrong-password"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_bad.status(), StatusCode::UNAUTHORIZED);

    let login_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": email,
                        "password": password,
                        "deviceLabel": "Mobile Browser"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_ok.status(), StatusCode::OK);
    let cookie_2 = extract_session_cookie(login_ok.headers()).expect("second session cookie");

    // 6. List sessions -> 2 active sessions, one marked isCurrent
    let sessions_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/sessions")
                .header(header::COOKIE, &cookie_2)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sessions_res.status(), StatusCode::OK);
    let sessions = read_json(sessions_res.into_body()).await;
    let list = sessions.as_array().expect("sessions array");
    assert_eq!(list.len(), 2);
    let other_session_id = list
        .iter()
        .find(|s| s["isCurrent"] == false)
        .and_then(|s| s["id"].as_str())
        .expect("non-current session")
        .to_string();

    // 7. Revoke other session -> 204; cookie_1 is now 401
    let revoke_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/auth/sessions/{other_session_id}"))
                .header(header::COOKIE, &cookie_2)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revoke_res.status(), StatusCode::NO_CONTENT);

    let me_revoked = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &cookie_1)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_revoked.status(), StatusCode::UNAUTHORIZED);

    // 8. Logout cookie_2 -> 204; cookie_2 is now 401
    let logout_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/logout")
                .header(header::COOKIE, &cookie_2)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_res.status(), StatusCode::NO_CONTENT);

    let me_after_logout = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &cookie_2)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_after_logout.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn claim_account_links_assisted_record_and_rejects_reuse() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    let unique = Uuid::new_v4();
    let site_id = Uuid::new_v4();
    let coord_id = Uuid::new_v4();
    let record_id = Uuid::new_v4();
    let raw_token = format!("claim-token-{unique}");
    let token_hash = hash_token(&raw_token);
    let coord_hash = hash_password("coord-demo-password-123").unwrap();

    sqlx::query("INSERT INTO sites (id, code, name, kind) VALUES ($1, $2, $3, 'barangay_hall')")
        .bind(site_id)
        .bind(format!("TEST-SITE-{unique}"))
        .bind("Test Site (fictional)")
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query(
        "INSERT INTO users (id, email, password_hash, display_name, role, site_id) VALUES ($1, $2, $3, 'Test Coord', 'coordinator', $4)",
    )
    .bind(coord_id)
    .bind(format!("coord-{unique}@demo.invalid"))
    .bind(coord_hash)
    .bind(site_id)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, display_name, legal_name, domain, subsector, practice,
            general_location, followup_mode, followup_coordinator_id,
            intake_source, intake_site_id, intake_coordinator_id,
            acknowledged_info_use, account_state, app_state
        )
        VALUES (
            $1, NULL, 'Assisted Artist (fictional)', 'Assisted Artist Legal (fictional)',
            'Visual Arts', 'Painting', 'Watercolor murals',
            'Demo Area (fictional)', 'coordinator_mediated', $2,
            'assisted', $3, $2, true, 'invited', 'verified'
        )
        "#,
    )
    .bind(record_id)
    .bind(coord_id)
    .bind(site_id)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO claim_tokens (creative_record_id, token_hash, issued_by_user_id, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(record_id)
    .bind(&token_hash)
    .bind(coord_id)
    .bind(Utc::now() + Duration::days(7))
    .execute(&pool)
    .await
    .unwrap();

    let app = routes::router(AppState {
        pool: pool.clone(),
        cookie_secure: false,
        storage: ObjectStorage::local_temp(),
        rate_limiter: AuthRateLimiter::with_limit(1000),
    });

    let claim_email = format!("claimed-{unique}@demo.invalid");
    let claim_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/claim")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "token": raw_token,
                        "email": claim_email,
                        "password": "claimed-password-1234"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(claim_res.status(), StatusCode::OK);
    let cookie = extract_session_cookie(claim_res.headers()).expect("session cookie on claim");
    let user_body = read_json(claim_res.into_body()).await;
    let claimed_user_id = Uuid::parse_str(user_body["id"].as_str().unwrap()).unwrap();
    assert_eq!(user_body["displayName"], "Assisted Artist (fictional)");

    // Verify record linked and account_state = 'active'
    let (linked_user_id, account_state): (Option<Uuid>, String) =
        sqlx::query_as("SELECT user_id, account_state FROM creative_records WHERE id = $1")
            .bind(record_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(linked_user_id, Some(claimed_user_id));
    assert_eq!(account_state, "active");

    // Verify audit event appended
    let audit_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE entity_type = 'creative_record' AND entity_id = $1 AND action = 'account_claimed'",
    )
    .bind(record_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit_count, 1);

    // Verify session cookie works on /me
    let me_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_res.status(), StatusCode::OK);

    // Verify token cannot be reused
    let reuse_res = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/claim")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "token": raw_token,
                        "email": format!("second-{unique}@demo.invalid"),
                        "password": "claimed-password-1234"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reuse_res.status(), StatusCode::BAD_REQUEST);
}
