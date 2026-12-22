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

fn png_chunk(chunk_type: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut chunk = Vec::with_capacity(12 + data.len());
    chunk.extend_from_slice(&(data.len() as u32).to_be_bytes());
    chunk.extend_from_slice(chunk_type);
    chunk.extend_from_slice(data);
    chunk.extend_from_slice(&[0u8; 4]);
    chunk
}

fn multipart_png_body(boundary: &str, filename: &str, content: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

#[tokio::test]
async fn dsar_export_and_withdrawal_anonymization_enforce_ra10173() {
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

    let creative_id = Uuid::new_v4();
    let council_id = Uuid::new_v4();
    let record_id = Uuid::new_v4();

    let creative_email = format!("dsar-cr-{unique}@demo.invalid");
    let council_email = format!("dsar-cn-{unique}@demo.invalid");

    for (uid, email, role) in [
        (creative_id, &creative_email, "creative"),
        (council_id, &council_email, "council"),
    ] {
        sqlx::query(
            r#"
            INSERT INTO users (id, email, password_hash, display_name, role)
            VALUES ($1, $2, $3, 'Privacy Tester (fictional)', $4)
            "#,
        )
        .bind(uid)
        .bind(email)
        .bind(&pw_hash)
        .bind(role)
        .execute(&pool)
        .await
        .unwrap();
    }

    let creative_cookie = login_user(&app, &creative_email, pw).await;
    let council_cookie = login_user(&app, &council_email, pw).await;

    let secret_internal = format!("INTERNAL-ONLY-NOTE-{unique}");
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, council_reference, display_name, legal_name,
            domain, subsector, practice, general_location,
            followup_mode, followup_channel, intake_source,
            acknowledged_info_use, internal_notes, account_state,
            app_state, opted_in, public_review_state
        )
        VALUES (
            $1, $2, $3, 'DSAR Artist (fictional)', 'DSAR Legal (fictional)',
            'Design', 'Architecture', 'Civic drafting', 'Demo Area',
            'own_channel', $4, 'self_service',
            true, $5, 'active',
            'verified', true, 'approved'
        )
        "#,
    )
    .bind(record_id)
    .bind(creative_id)
    .bind(format!("CCZ-DSAR-{unique}"))
    .bind(&creative_email)
    .bind(&secret_internal)
    .execute(&pool)
    .await
    .unwrap();

    // Add a council-only internal_notes_updated audit event
    sqlx::query(
        r#"
        INSERT INTO audit_events (actor_id, actor_role, entity_type, entity_id, action)
        VALUES ($1, 'council', 'creative_record', $2, 'internal_notes_updated')
        "#,
    )
    .bind(council_id)
    .bind(record_id)
    .execute(&pool)
    .await
    .unwrap();

    // Upload a PNG sample owned by the creative
    let mut png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    png.extend_from_slice(&png_chunk(b"IHDR", &[0u8; 13]));
    png.extend_from_slice(&png_chunk(b"IEND", &[]));
    let boundary = "junto-dsar-boundary";
    let up_body = multipart_png_body(boundary, "dsar-sample.png", &png);

    let up_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/uploads")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .header(header::COOKIE, &creative_cookie)
                .body(Body::from(up_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up_res.status(), StatusCode::CREATED);
    let up_json = read_json(up_res.into_body()).await;
    let upload_id = up_json["id"].as_str().unwrap().to_string();

    // 1. DSAR Export -> 200, includes account/record/uploads, excludes internalNotes & internal_notes_updated
    let export_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/records/me/export")
                .header(header::COOKIE, &creative_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(export_res.status(), StatusCode::OK);
    let export_text = read_text(export_res.into_body()).await;
    assert!(!export_text.contains(&secret_internal));
    assert!(!export_text.contains("internalNotes"));
    assert!(!export_text.contains("internal_notes_updated"));

    let export_json: Value = serde_json::from_str(&export_text).unwrap();
    assert_eq!(export_json["account"]["email"], creative_email);
    assert_eq!(export_json["record"]["id"], record_id.to_string());
    assert_eq!(export_json["uploads"].as_array().unwrap().len(), 1);

    let dsar_audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action = 'data_export_requested'",
    )
    .bind(record_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(dsar_audit, 1);

    // 2. Anonymize: 403 non-council, 409 without withdrawal case
    let anon_body = json!({ "reason": "RA 10173 withdrawal completed." }).to_string();
    let non_council_anon = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{record_id}/anonymize"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &creative_cookie)
                .body(Body::from(anon_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(non_council_anon.status(), StatusCode::FORBIDDEN);

    let no_case_anon = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{record_id}/anonymize"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(anon_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_case_anon.status(), StatusCode::CONFLICT);

    // Creative opens withdrawal case -> council anonymizes -> 200
    let withdraw_body = json!({
        "kind": "withdrawal",
        "reason": "Please erase my personal record."
    })
    .to_string();
    let withdraw_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/records/{record_id}/cases"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &creative_cookie)
                .body(Body::from(withdraw_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(withdraw_res.status(), StatusCode::CREATED);

    let ok_anon = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{record_id}/anonymize"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(anon_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_anon.status(), StatusCode::OK);
    let anon_json = read_json(ok_anon.into_body()).await;
    assert_eq!(anon_json["uploadsDeleted"], 1);
    assert!(anon_json["sessionsRevoked"].as_i64().unwrap() >= 1);

    // Upload URL is now 404, creative session is now 401, public directory returns 404
    let up_after = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/uploads/{upload_id}/url"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(up_after.status(), StatusCode::NOT_FOUND);

    let me_after = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &creative_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_after.status(), StatusCode::UNAUTHORIZED);

    let dir_after = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/public/directory/{record_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dir_after.status(), StatusCode::NOT_FOUND);

    let anon_audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action = 'record_anonymized'",
    )
    .bind(record_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(anon_audit, 1);
}

#[tokio::test]
async fn guidance_cms_crud_and_public_visibility() {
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

    let creative_email = format!("guid-cr-{unique}@demo.invalid");
    let council_email = format!("guid-cn-{unique}@demo.invalid");

    for (email, role) in [(&creative_email, "creative"), (&council_email, "council")] {
        sqlx::query(
            r#"
            INSERT INTO users (email, password_hash, display_name, role)
            VALUES ($1, $2, 'Guidance Tester (fictional)', $3)
            "#,
        )
        .bind(email)
        .bind(&pw_hash)
        .bind(role)
        .execute(&pool)
        .await
        .unwrap();
    }

    let creative_cookie = login_user(&app, &creative_email, pw).await;
    let council_cookie = login_user(&app, &council_email, pw).await;

    // 1. Public guidance returns 8 DB-seeded cards
    let pub_initial = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/public/guidance")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_initial.status(), StatusCode::OK);
    let pub_json = read_json(pub_initial.into_body()).await;
    assert_eq!(pub_json["items"].as_array().unwrap().len(), 8);

    // 2. Non-council gets 403 on /council/guidance
    let cr_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/guidance")
                .header(header::COOKIE, &creative_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cr_list.status(), StatusCode::FORBIDDEN);

    // 3. Council creates a published guidance card -> appears on /public/guidance
    let custom_title = format!("Custom Guidance {unique}");
    let create_body = json!({
        "topic": "support",
        "title": custom_title,
        "summary": "Summary for custom guidance card.",
        "points": ["First point", "Second point"],
        "sourceLabel": "Council desk (draft)",
        "lastReviewed": "2026-12-22",
        "nextStepLabel": "Browse directory",
        "nextStepPath": "/directory",
        "sortOrder": 95,
        "isPublished": true
    })
    .to_string();

    let create_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/council/guidance")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(create_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let created = read_json(create_res.into_body()).await;
    let card_id = created["id"].as_str().unwrap().to_string();

    let pub_after_create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/public/guidance")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let pub_after_text = read_text(pub_after_create.into_body()).await;
    assert!(pub_after_text.contains(&custom_title));

    // 4. Council unpublishes card -> hidden from /public/guidance
    let unpub_body = json!({
        "topic": "support",
        "title": custom_title,
        "summary": "Updated summary.",
        "points": ["First point"],
        "sourceLabel": "Council desk (draft)",
        "lastReviewed": "2026-12-22",
        "isPublished": false
    })
    .to_string();

    let patch_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/council/guidance/{card_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(unpub_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patch_res.status(), StatusCode::OK);

    let pub_after_unpub = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/public/guidance")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let pub_unpub_text = read_text(pub_after_unpub.into_body()).await;
    assert!(!pub_unpub_text.contains(&custom_title));

    // 5. Council deletes card -> 204
    let del_res = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/council/guidance/{card_id}"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_res.status(), StatusCode::NO_CONTENT);
}
