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

async fn read_json(body: Body) -> Value {
    let bytes = body.collect().await.expect("collect body").to_bytes();
    let text = String::from_utf8(bytes.to_vec()).expect("valid utf8");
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
async fn origin_csrf_guard_blocks_cross_origin_mutations() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    let app = routes::router(AppState::new_for_test(pool));
    let body = json!({
        "email": "nobody@demo.invalid",
        "password": "invalid-password-123"
    })
    .to_string();

    // 1. Cross-origin POST is rejected with 403 Forbidden
    let evil_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ORIGIN, "https://evil.example")
                .body(Body::from(body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(evil_res.status(), StatusCode::FORBIDDEN);

    // 2. Allowed Origin passes through the CSRF guard (reaches auth -> 401)
    let allowed_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ORIGIN, "http://localhost:5173")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(allowed_res.status(), StatusCode::UNAUTHORIZED);

    // 3. Safe GET with any Origin is not blocked by the mutation guard
    let get_res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/health")
                .header(header::ORIGIN, "https://evil.example")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn council_settings_updates_public_directory_contact_route() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    let app = routes::router(AppState::new_for_test(pool.clone()));
    let password = "prelaunch-test-password-2026";
    let pw_hash = hash_password(password).expect("hash password");

    let creative_id = Uuid::new_v4();
    let creative_email = format!("prelaunch-creative-{creative_id}@demo.invalid");
    sqlx::query(
        r#"
        INSERT INTO users (id, email, password_hash, display_name, role)
        VALUES ($1, $2, $3, 'Prelaunch Creative (fictional)', 'creative')
        "#,
    )
    .bind(creative_id)
    .bind(&creative_email)
    .bind(&pw_hash)
    .execute(&pool)
    .await
    .expect("insert creative");

    let council_id = Uuid::new_v4();
    let council_email = format!("prelaunch-council-{council_id}@demo.invalid");
    sqlx::query(
        r#"
        INSERT INTO users (id, email, password_hash, display_name, role)
        VALUES ($1, $2, $3, 'Prelaunch Council (fictional)', 'council')
        "#,
    )
    .bind(council_id)
    .bind(&council_email)
    .bind(&pw_hash)
    .execute(&pool)
    .await
    .expect("insert council");

    let record_id = Uuid::new_v4();
    let council_ref = format!("ZCCC-PRE-{record_id}");
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, council_reference, display_name, legal_name,
            domain, subsector, practice, skills, general_location,
            interests, followup_mode, followup_channel, evidence_items,
            account_state, app_state, opted_in, public_review_state
        )
        VALUES (
            $1, $2, $3, 'Prelaunch Listed Studio (fictional)', 'Prelaunch Listed Studio Legal (fictional)',
            'design', 'Graphic Design', 'Editorial Layout',
            '["typography"]'::jsonb, 'Demo District',
            '["referrals"]'::jsonb, 'direct', 'email', '[]'::jsonb,
            'active', 'verified', true, 'approved'
        )
        "#,
    )
    .bind(record_id)
    .bind(creative_id)
    .bind(&council_ref)
    .execute(&pool)
    .await
    .expect("insert public record");

    let creative_cookie = login_user(&app, &creative_email, password).await;
    let council_cookie = login_user(&app, &council_email, password).await;

    // 1. Non-council receives 403 on GET and PATCH /api/v1/council/settings
    let non_council_get = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/settings")
                .header(header::COOKIE, &creative_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(non_council_get.status(), StatusCode::FORBIDDEN);

    let non_council_patch = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/v1/council/settings")
                .header(header::COOKIE, &creative_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "councilInquiryRoute": "Blocked" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(non_council_patch.status(), StatusCode::FORBIDDEN);

    // 2. Council reads current settings
    let initial_get = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/settings")
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(initial_get.status(), StatusCode::OK);
    let initial_json = read_json(initial_get.into_body()).await;
    let original_route = initial_json["councilInquiryRoute"]
        .as_str()
        .expect("councilInquiryRoute string")
        .to_string();

    // 3. Council updates inquiry route
    let updated_route = format!("ZCCC Desk ({record_id}) — inquiry@zccc.example.invalid");
    let patch_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/v1/council/settings")
                .header(header::COOKIE, &council_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "councilInquiryRoute": updated_route }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patch_res.status(), StatusCode::OK);
    let patch_json = read_json(patch_res.into_body()).await;
    assert_eq!(patch_json["councilInquiryRoute"], updated_route);

    // 4. Public directory immediately reflects updated route
    let dir_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/public/directory/{record_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dir_res.status(), StatusCode::OK);
    let dir_json = read_json(dir_res.into_body()).await;
    assert_eq!(dir_json["councilInquiryRoute"], updated_route);

    // Restore original route so parallel/subsequent tests see clean default
    let restore_res = app
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri("/api/v1/council/settings")
                .header(header::COOKIE, &council_cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "councilInquiryRoute": original_route }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(restore_res.status(), StatusCode::OK);
}
