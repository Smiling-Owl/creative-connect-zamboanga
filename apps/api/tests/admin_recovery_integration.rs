#![forbid(unsafe_code)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use junto_api::auth::{hash_password, SESSION_COOKIE_NAME};
use junto_api::jobs::{enqueue_scheduled_digests, process_next_job, JOB_OVERDUE_REVIEW_DIGEST};
use junto_api::notifications::NotificationClient;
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

async fn login_user(app: &axum::Router, email: &str, pw: &str) -> (StatusCode, Option<String>) {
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
    let status = res.status();
    let cookie = extract_session_cookie(res.headers());
    (status, cookie)
}

#[tokio::test]
async fn staff_admin_invite_session_revocation_and_deactivation_flow() {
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
    let pw = "demo-password-1234";
    let pw_hash = hash_password(pw).unwrap();

    let council_email = format!("adm-cn-{unique}@demo.invalid");
    let creative_email = format!("adm-cr-{unique}@demo.invalid");

    for (email, role) in [(&council_email, "council"), (&creative_email, "creative")] {
        sqlx::query(
            r#"
            INSERT INTO users (email, password_hash, display_name, role)
            VALUES ($1, $2, 'Admin Tester (fictional)', $3)
            "#,
        )
        .bind(email)
        .bind(&pw_hash)
        .bind(role)
        .execute(&pool)
        .await
        .unwrap();
    }

    let (_, council_cookie) = login_user(&app, &council_email, pw).await;
    let council_cookie = council_cookie.unwrap();
    let (_, creative_cookie) = login_user(&app, &creative_email, pw).await;
    let creative_cookie = creative_cookie.unwrap();

    // 1. Non-council gets 403 on /council/sites and /council/staff
    for path in ["/api/v1/council/sites", "/api/v1/council/staff"] {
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

    // 2. Council creates a new site -> 201
    let site_code = format!("HUB-{unique}")
        .chars()
        .take(24)
        .collect::<String>();
    let site_body = json!({
        "code": site_code,
        "name": "Demo Site C — Cultural Hall (fictional)",
        "kind": "barangay_hall"
    })
    .to_string();
    let site_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/council/sites")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(site_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(site_res.status(), StatusCode::CREATED);
    let site_json = read_json(site_res.into_body()).await;
    let site_id = site_json["id"].as_str().unwrap().to_string();

    // 3. Council invites a new coordinator -> 201
    let invite_email = format!("new-coord-{unique}@demo.invalid");
    let invite_body = json!({
        "email": invite_email,
        "displayName": "New Coordinator (fictional)",
        "role": "coordinator",
        "siteId": site_id
    })
    .to_string();
    let invite_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/council/staff/invite")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(invite_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(invite_res.status(), StatusCode::CREATED);
    let invite_json = read_json(invite_res.into_body()).await;
    let raw_token = invite_json["token"].as_str().unwrap().to_string();

    // 4. Coordinator accepts invite -> 201 + session cookie -> /auth/me 200
    let accept_body = json!({
        "token": raw_token,
        "password": "coord-new-password-1234"
    })
    .to_string();
    let accept_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/accept-staff-invite")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(accept_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(accept_res.status(), StatusCode::CREATED);
    let coord_cookie = extract_session_cookie(accept_res.headers()).expect("coord cookie");
    let coord_user = read_json(accept_res.into_body()).await;
    let coord_id = coord_user["id"].as_str().unwrap().to_string();
    assert_eq!(coord_user["role"], "coordinator");

    let me_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &coord_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_ok.status(), StatusCode::OK);

    // 5. Council revokes all sessions for coordinator -> /auth/me immediately 401
    let revoke_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/staff/{coord_id}/revoke-sessions"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revoke_res.status(), StatusCode::OK);
    let revoke_json = read_json(revoke_res.into_body()).await;
    assert_eq!(revoke_json["revokedCount"], 1);

    let me_revoked = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &coord_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_revoked.status(), StatusCode::UNAUTHORIZED);

    // 6. Coordinator logs back in, then council deactivates them -> session & login blocked
    let (relogin_status, coord_cookie_2) =
        login_user(&app, &invite_email, "coord-new-password-1234").await;
    assert_eq!(relogin_status, StatusCode::OK);
    let coord_cookie_2 = coord_cookie_2.unwrap();

    let deactivate_body = json!({ "isActive": false }).to_string();
    let deact_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/council/staff/{coord_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(deactivate_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(deact_res.status(), StatusCode::OK);

    let me_deactivated = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &coord_cookie_2)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_deactivated.status(), StatusCode::UNAUTHORIZED);

    let (blocked_login, _) = login_user(&app, &invite_email, "coord-new-password-1234").await;
    assert_eq!(blocked_login, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn password_reset_and_daily_digest_scheduler_enforce_invariants() {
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
    let email = format!("reset-{unique}@demo.invalid");
    let old_pw = "old-password-1234";
    let new_pw = "new-password-5678";
    let pw_hash = hash_password(old_pw).unwrap();

    sqlx::query(
        r#"
        INSERT INTO users (email, password_hash, display_name, role)
        VALUES ($1, $2, 'Reset Tester (fictional)', 'creative')
        "#,
    )
    .bind(&email)
    .bind(&pw_hash)
    .execute(&pool)
    .await
    .unwrap();

    let (login_ok, prior_cookie) = login_user(&app, &email, old_pw).await;
    assert_eq!(login_ok, StatusCode::OK);
    let prior_cookie = prior_cookie.unwrap();

    // 1. Password reset request returns 200 for both unknown and known emails
    let unknown_body = json!({ "email": "missing-user@demo.invalid" }).to_string();
    let unknown_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/password-reset/request")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(unknown_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unknown_res.status(), StatusCode::OK);

    let known_body = json!({ "email": email }).to_string();
    let known_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/password-reset/request")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(known_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(known_res.status(), StatusCode::OK);

    // Extract the queued token from the jobs payload
    let job_text: String = sqlx::query_scalar(
        r#"
        SELECT payload->>'text'
        FROM jobs
        WHERE kind = 'send_email'
          AND payload->>'to' = $1
        ORDER BY id DESC
        LIMIT 1
        "#,
    )
    .bind(&email)
    .fetch_one(&pool)
    .await
    .unwrap();
    let reset_token = job_text.rsplit(": ").next().unwrap().trim().to_string();

    // 2. Confirm reset -> updates password and revokes prior session
    let confirm_body = json!({
        "token": reset_token,
        "newPassword": new_pw
    })
    .to_string();
    let confirm_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/password-reset/confirm")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(confirm_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(confirm_res.status(), StatusCode::OK);

    let (old_status, _) = login_user(&app, &email, old_pw).await;
    assert_eq!(old_status, StatusCode::UNAUTHORIZED);

    let prior_me = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &prior_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prior_me.status(), StatusCode::UNAUTHORIZED);

    let (new_status, _) = login_user(&app, &email, new_pw).await;
    assert_eq!(new_status, StatusCode::OK);

    // Token reuse rejected -> 400
    let reuse_res = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/password-reset/confirm")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(confirm_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reuse_res.status(), StatusCode::BAD_REQUEST);

    // 3. Scheduled digest is idempotent per UTC day and processes to succeeded
    let overdue_id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, display_name, legal_name, domain, subsector, practice,
            general_location, followup_mode, followup_channel, intake_source,
            acknowledged_info_use, app_state, latest_receipt_at
        )
        VALUES (
            $1, 'Overdue Creative', 'Overdue Legal', 'Design', 'Architecture', 'Drafting',
            'Demo Area', 'own_channel', 'overdue@demo.invalid', 'self_service',
            true, 'received', now() - interval '6 days'
        )
        "#,
    )
    .bind(overdue_id)
    .execute(&pool)
    .await
    .unwrap();

    let first_count = enqueue_scheduled_digests(&pool).await.unwrap();
    assert!(first_count >= 1);
    let second_count = enqueue_scheduled_digests(&pool).await.unwrap();
    assert_eq!(second_count, 0);

    let digest_count_today: i64 = sqlx::query_scalar(
        r#"
        SELECT count(*)
        FROM jobs
        WHERE kind = $1
          AND created_at >= date_trunc('day', now() AT TIME ZONE 'UTC')
        "#,
    )
    .bind(JOB_OVERDUE_REVIEW_DIGEST)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(digest_count_today, 1);

    let noop = NotificationClient::Noop;
    for _ in 0..20 {
        if !process_next_job(&pool, &noop).await.unwrap() {
            break;
        }
    }

    let digest_state: String = sqlx::query_scalar(
        r#"
        SELECT state
        FROM jobs
        WHERE kind = $1
        ORDER BY id DESC
        LIMIT 1
        "#,
    )
    .bind(JOB_OVERDUE_REVIEW_DIGEST)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(digest_state, "succeeded");
}
