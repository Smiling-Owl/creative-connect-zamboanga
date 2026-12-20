#![forbid(unsafe_code)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use junto_api::auth::{hash_password, SESSION_COOKIE_NAME};
use junto_api::jobs::{enqueue_job, process_next_job, JOB_SEND_EMAIL};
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

async fn read_bytes(body: Body) -> Vec<u8> {
    body.collect()
        .await
        .expect("collect body")
        .to_bytes()
        .to_vec()
}

async fn read_json(body: Body) -> Value {
    let bytes = read_bytes(body).await;
    serde_json::from_slice(&bytes).expect("valid json")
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

fn multipart_file_body(boundary: &str, filename: &str, content: &[u8]) -> Vec<u8> {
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
async fn upload_strips_png_exif_rejects_spoofed_and_enforces_privacy() {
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

    let owner_email = format!("up-owner-{unique}@demo.invalid");
    let other_email = format!("up-other-{unique}@demo.invalid");
    let council_email = format!("up-council-{unique}@demo.invalid");

    for (email, role) in [
        (&owner_email, "creative"),
        (&other_email, "creative"),
        (&council_email, "council"),
    ] {
        sqlx::query(
            r#"
            INSERT INTO users (email, password_hash, display_name, role)
            VALUES ($1, $2, 'Upload Tester (fictional)', $3)
            "#,
        )
        .bind(email)
        .bind(&pw_hash)
        .bind(role)
        .execute(&pool)
        .await
        .unwrap();
    }

    let owner_cookie = login_user(&app, &owner_email, pw).await;
    let other_cookie = login_user(&app, &other_email, pw).await;
    let council_cookie = login_user(&app, &council_email, pw).await;

    // 1. Valid PNG with synthetic eXIf chunk -> 201, exifStripped = true, download has NO eXIf
    let mut png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    png.extend_from_slice(&png_chunk(b"IHDR", &[0u8; 13]));
    png.extend_from_slice(&png_chunk(b"eXIf", b"GPS-SECRET-COORDS"));
    png.extend_from_slice(&png_chunk(b"IEND", &[]));

    let boundary = "junto-test-boundary";
    let body = multipart_file_body(boundary, "sample.png", &png);
    let upload_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/uploads")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .header(header::COOKIE, &owner_cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upload_res.status(), StatusCode::CREATED);
    let upload_json = read_json(upload_res.into_body()).await;
    assert_eq!(upload_json["contentType"], "image/png");
    assert_eq!(upload_json["exifStripped"], true);
    let upload_id = upload_json["id"].as_str().unwrap().to_string();

    // Owner can get URL and download bytes without eXIf chunk
    let url_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/uploads/{upload_id}/url"))
                .header(header::COOKIE, &owner_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(url_res.status(), StatusCode::OK);

    let dl_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/uploads/{upload_id}/download"))
                .header(header::COOKIE, &owner_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dl_res.status(), StatusCode::OK);
    let dl_bytes = read_bytes(dl_res.into_body()).await;
    assert!(!dl_bytes.windows(4).any(|w| w == b"eXIf"));
    assert!(dl_bytes.windows(4).any(|w| w == b"IHDR"));

    // Council can also access private upload
    let council_url = app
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
    assert_eq!(council_url.status(), StatusCode::OK);

    // Guest and other creative receive 403 on private upload
    let guest_url = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/uploads/{upload_id}/url"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(guest_url.status(), StatusCode::FORBIDDEN);

    let other_dl = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/uploads/{upload_id}/download"))
                .header(header::COOKIE, &other_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(other_dl.status(), StatusCode::FORBIDDEN);

    // 2. Spoofed bytes return 400
    let spoofed = multipart_file_body(boundary, "fake.png", b"not a real png file");
    let bad_res = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/uploads")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .header(header::COOKIE, &owner_cookie)
                .body(Body::from(spoofed))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn jobs_queue_succeeds_retries_dead_letters_and_council_jobs_endpoint_is_role_gated() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    let app = routes::router(AppState {
        pool: pool.clone(),
        cookie_secure: false,
        storage: ObjectStorage::local_temp(),
        rate_limiter: AuthRateLimiter::with_limit(1000),
    });

    // 1. Enqueue & process job with NoopNotifier -> succeeded
    let mut tx = pool.begin().await.unwrap();
    let ok_job_id = enqueue_job(
        &mut tx,
        JOB_SEND_EMAIL,
        json!({
            "to": "job-ok@demo.invalid",
            "subject": "Test",
            "text": "Hello"
        }),
        None,
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();

    // Drain queued jobs with NoopNotifier until ok_job_id succeeds
    let noop = NotificationClient::Noop;
    for _ in 0..20 {
        if !process_next_job(&pool, &noop).await.unwrap() {
            break;
        }
    }
    let ok_state: String = sqlx::query_scalar("SELECT state FROM jobs WHERE id = $1")
        .bind(ok_job_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(ok_state, "succeeded");

    // 2. Enqueue a max_attempts=2 job and process with failing notifier -> retry -> dead_letter
    let fail_payload = json!({ "to": "fail@demo.invalid", "subject": "Fail", "text": "Retry" });
    let fail_job_id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO jobs (kind, payload, max_attempts)
        VALUES ('send_email', $1, 2)
        RETURNING id
        "#,
    )
    .bind(fail_payload)
    .fetch_one(&pool)
    .await
    .unwrap();

    let failing = NotificationClient::failing("simulated provider outage");
    let _ = process_next_job(&pool, &failing).await.unwrap();

    // Force run_after to now() for immediate second attempt
    sqlx::query("UPDATE jobs SET run_after = now() - interval '1 second' WHERE id = $1")
        .bind(fail_job_id)
        .execute(&pool)
        .await
        .unwrap();
    let _ = process_next_job(&pool, &failing).await.unwrap();

    let (fail_state, attempts): (String, i32) =
        sqlx::query_as("SELECT state, attempts FROM jobs WHERE id = $1")
            .bind(fail_job_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(fail_state, "dead_letter");
    assert_eq!(attempts, 2);

    // 3. GET /api/v1/council/jobs -> 403 for creative, 200 for council
    let unique = Uuid::new_v4();
    let pw = "demo-password-1234";
    let pw_hash = hash_password(pw).unwrap();
    let c_email = format!("job-cr-{unique}@demo.invalid");
    let m_email = format!("job-cn-{unique}@demo.invalid");

    for (email, role) in [(&c_email, "creative"), (&m_email, "council")] {
        sqlx::query(
            r#"
            INSERT INTO users (email, password_hash, display_name, role)
            VALUES ($1, $2, 'Job Tester (fictional)', $3)
            "#,
        )
        .bind(email)
        .bind(&pw_hash)
        .bind(role)
        .execute(&pool)
        .await
        .unwrap();
    }

    let c_cookie = login_user(&app, &c_email, pw).await;
    let m_cookie = login_user(&app, &m_email, pw).await;

    let forbidden = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/jobs")
                .header(header::COOKIE, &c_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    let ok_res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/jobs")
                .header(header::COOKIE, &m_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_res.status(), StatusCode::OK);
    let jobs_json = read_json(ok_res.into_body()).await;
    assert!(!jobs_json.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn record_uploads_listing_and_council_takedown_flow() {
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

    let owner_id = Uuid::new_v4();
    let other_id = Uuid::new_v4();
    let council_id = Uuid::new_v4();
    let record_id = Uuid::new_v4();

    let owner_email = format!("td-owner-{unique}@demo.invalid");
    let other_email = format!("td-other-{unique}@demo.invalid");
    let council_email = format!("td-council-{unique}@demo.invalid");

    for (uid, email, role) in [
        (owner_id, &owner_email, "creative"),
        (other_id, &other_email, "creative"),
        (council_id, &council_email, "council"),
    ] {
        sqlx::query(
            r#"
            INSERT INTO users (id, email, password_hash, display_name, role)
            VALUES ($1, $2, $3, 'Takedown Tester (fictional)', $4)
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

    let owner_cookie = login_user(&app, &owner_email, pw).await;
    let other_cookie = login_user(&app, &other_email, pw).await;
    let council_cookie = login_user(&app, &council_email, pw).await;

    // Upload PNG first (without creativeRecordId, simulating intake Step 3 before submit)
    let mut png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    png.extend_from_slice(&png_chunk(b"IHDR", &[0u8; 13]));
    png.extend_from_slice(&png_chunk(b"IEND", &[]));

    let boundary = "junto-takedown-boundary";
    let body = multipart_file_body(boundary, "evidence.png", &png);
    let upload_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/uploads")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .header(header::COOKIE, &owner_cookie)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upload_res.status(), StatusCode::CREATED);
    let upload_json = read_json(upload_res.into_body()).await;
    let upload_id = upload_json["id"].as_str().unwrap().to_string();

    // Link upload ID inside creative_records.evidence_items
    let evidence_json = json!([
        {
            "id": upload_id,
            "kind": "sample",
            "label": "evidence.png",
            "summary": "Uploaded sample (image/png, EXIF stripped)",
            "approvedForPublic": true
        }
    ]);
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, display_name, legal_name, domain, subsector, practice,
            general_location, followup_mode, followup_channel, evidence_items,
            intake_source, acknowledged_info_use, app_state
        )
        VALUES (
            $1, $2, 'Takedown Artist', 'Takedown Legal', 'Design', 'Architecture',
            'Drafting', 'Demo Area', 'own_channel', $3, $4,
            'self_service', true, 'verified'
        )
        "#,
    )
    .bind(record_id)
    .bind(owner_id)
    .bind(&owner_email)
    .bind(evidence_json)
    .execute(&pool)
    .await
    .unwrap();

    // 1. Other creative gets 403 on GET /api/v1/records/{id}/uploads; owner & council get 200
    let other_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/records/{record_id}/uploads"))
                .header(header::COOKIE, &other_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(other_list.status(), StatusCode::FORBIDDEN);

    let council_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/records/{record_id}/uploads"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(council_list.status(), StatusCode::OK);
    let list_json = read_json(council_list.into_body()).await;
    assert_eq!(list_json.as_array().unwrap().len(), 1);
    assert_eq!(list_json[0]["id"], upload_id);

    // 2. Non-council gets 403 on POST /api/v1/council/uploads/{id}/takedown
    let td_body = json!({ "reason": "Contains third-party private document." }).to_string();
    let owner_td = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/uploads/{upload_id}/takedown"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &owner_cookie)
                .body(Body::from(td_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(owner_td.status(), StatusCode::FORBIDDEN);

    // 3. Council takes down upload -> 200, subsequent /url & /download -> 404, audit logged
    let council_td = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/uploads/{upload_id}/takedown"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(td_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(council_td.status(), StatusCode::OK);

    let url_after = app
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
    assert_eq!(url_after.status(), StatusCode::NOT_FOUND);

    let dl_after = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/uploads/{upload_id}/download"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dl_after.status(), StatusCode::NOT_FOUND);

    let list_after = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/records/{record_id}/uploads"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_after.status(), StatusCode::OK);
    let list_after_json = read_json(list_after.into_body()).await;
    assert_eq!(list_after_json.as_array().unwrap().len(), 0);

    let audit_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE entity_id = $1 AND action = 'upload_taken_down'",
    )
    .bind(record_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit_count, 1);
}
