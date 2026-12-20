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

async fn read_json(body: Body) -> Value {
    let bytes = body.collect().await.expect("collect body").to_bytes();
    serde_json::from_slice(&bytes).expect("valid json")
}

async fn seed_coordinator(
    pool: &PgPool,
    app: &axum::Router,
    site_code: &str,
    email: &str,
) -> (Uuid, String) {
    let site_id = Uuid::new_v4();
    let user_id = Uuid::new_v4();
    let pw = "coord-demo-password-1234";
    let pw_hash = hash_password(pw).unwrap();

    sqlx::query("INSERT INTO sites (id, code, name, kind) VALUES ($1, $2, $3, 'barangay_hall')")
        .bind(site_id)
        .bind(site_code)
        .bind(format!("{site_code} (fictional)"))
        .execute(pool)
        .await
        .unwrap();

    sqlx::query(
        r#"
        INSERT INTO users (id, email, password_hash, display_name, role, site_id)
        VALUES ($1, $2, $3, 'Test Coordinator (fictional)', 'coordinator', $4)
        "#,
    )
    .bind(user_id)
    .bind(email)
    .bind(&pw_hash)
    .bind(site_id)
    .execute(pool)
    .await
    .unwrap();

    let login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": email,
                        "password": pw
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_res.status(), StatusCode::OK);
    let cookie = extract_session_cookie(login_res.headers()).expect("coord cookie");
    (site_id, cookie)
}

fn assisted_payload(name: &str) -> Value {
    json!({
        "displayName": name,
        "legalName": format!("{name} Legal"),
        "domain": "Performing Arts",
        "subsector": "Live music",
        "practice": "Community acoustic percussion",
        "skills": ["percussion", "live music"],
        "generalLocation": "Demo Site A Area (fictional)",
        "interests": ["showcases"],
        "followupMode": "coordinator_mediated",
        "followupChannel": null,
        "evidenceItems": [
            {
                "id": "ev-1",
                "kind": "assisted_description",
                "label": "Barangay stage performance (fictional)",
                "summary": "Coordinator-documented live folk percussion set.",
                "approvedForPublic": true
            }
        ],
        "acknowledgedInfoUse": true,
        "optedIn": false
    })
}

#[tokio::test]
async fn coordinator_idempotency_conflict_site_isolation_and_claim_token_flow() {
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
    let (site_a_id, cookie_a) = seed_coordinator(
        &pool,
        &app,
        &format!("SITE-A-{unique}"),
        &format!("coord-a-{unique}@demo.invalid"),
    )
    .await;
    let (_site_b_id, cookie_b) = seed_coordinator(
        &pool,
        &app,
        &format!("SITE-B-{unique}"),
        &format!("coord-b-{unique}@demo.invalid"),
    )
    .await;

    let idem_key = format!("idem-{unique}");
    let artist_name = format!("Assisted Creative {unique}");
    let create_body = assisted_payload(&artist_name).to_string();

    // 1. Idempotency-Key replay on POST /api/v1/records returns identical 201 and 1 DB row
    let first_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/records")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .header("idempotency-key", &idem_key)
                .body(Body::from(create_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(first_res.status(), StatusCode::CREATED);
    let first_rec = read_json(first_res.into_body()).await;
    let record_id = Uuid::parse_str(first_rec["id"].as_str().unwrap()).unwrap();

    let replay_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/records")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .header("idempotency-key", &idem_key)
                .body(Body::from(create_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay_res.status(), StatusCode::CREATED);
    let replay_rec = read_json(replay_res.into_body()).await;
    assert_eq!(first_rec["id"], replay_rec["id"]);
    assert_eq!(
        first_rec["councilReference"],
        replay_rec["councilReference"]
    );

    let row_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM creative_records WHERE intake_site_id = $1")
            .bind(site_a_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(row_count, 1);

    // 2. Stale baseVersion on PATCH /api/v1/records/{id} returns 409 version_conflict + currentRecord
    let mut patch_v1 = assisted_payload(&artist_name);
    patch_v1["practice"] = json!("Updated acoustic percussion");
    patch_v1["baseVersion"] = json!(1);
    let patch_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/records/{record_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(patch_v1.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patch_ok.status(), StatusCode::OK);

    let mut stale_patch = assisted_payload(&artist_name);
    stale_patch["practice"] = json!("Offline stale edit");
    stale_patch["baseVersion"] = json!(1);
    let conflict_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/records/{record_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(stale_patch.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(conflict_res.status(), StatusCode::CONFLICT);
    let conflict_body = read_json(conflict_res.into_body()).await;
    assert_eq!(conflict_body["code"], "version_conflict");
    assert_eq!(conflict_body["currentRecord"]["version"], 2);

    // 3. Site A coordinator lists & inspects Site A record, adds note, updates profile with consent
    let list_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/coordinator/records")
                .header(header::COOKIE, &cookie_a)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let list_json = read_json(list_res.into_body()).await;
    assert_eq!(list_json.as_array().unwrap().len(), 1);

    let detail_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/coordinator/records/{record_id}"))
                .header(header::COOKIE, &cookie_a)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(detail_res.status(), StatusCode::OK);

    let note_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/coordinator/records/{record_id}/notes"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(
                    json!({ "reason": "Confirmed availability for next hub check-in." })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(note_res.status(), StatusCode::CREATED);
    let note_json = read_json(note_res.into_body()).await;
    assert_eq!(note_json["action"], "coordinator_followup_note");

    // Consented profile update rejected when creativeConsented == false
    let mut no_consent = assisted_payload(&artist_name);
    no_consent["creativeConsented"] = json!(false);
    no_consent["baseVersion"] = json!(2);
    let no_consent_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/coordinator/records/{record_id}/profile"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(no_consent.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_consent_res.status(), StatusCode::BAD_REQUEST);

    // Consented profile update succeeds when creativeConsented == true
    let mut with_consent = assisted_payload(&artist_name);
    with_consent["practice"] = json!("Consented acoustic percussion update");
    with_consent["creativeConsented"] = json!(true);
    with_consent["baseVersion"] = json!(2);
    let consent_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/coordinator/records/{record_id}/profile"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(with_consent.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(consent_res.status(), StatusCode::OK);
    let consent_json = read_json(consent_res.into_body()).await;
    assert_eq!(consent_json["version"], 3);

    // 4. Site B coordinator gets 403 Forbidden on all Site A record endpoints
    let b_get = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/coordinator/records/{record_id}"))
                .header(header::COOKIE, &cookie_b)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(b_get.status(), StatusCode::FORBIDDEN);

    let b_note_body = json!({ "reason": "Cross-site attempt" }).to_string();
    let b_note = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/coordinator/records/{record_id}/notes"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_b)
                .body(Body::from(b_note_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(b_note.status(), StatusCode::FORBIDDEN);

    let b_claim = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!(
                    "/api/v1/coordinator/records/{record_id}/claim-token"
                ))
                .header(header::COOKIE, &cookie_b)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(b_claim.status(), StatusCode::FORBIDDEN);

    // 5. Site A coordinator issues claim token -> succeeds on POST /api/v1/auth/claim
    let token_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!(
                    "/api/v1/coordinator/records/{record_id}/claim-token"
                ))
                .header(header::COOKIE, &cookie_a)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(token_res.status(), StatusCode::CREATED);
    let token_json = read_json(token_res.into_body()).await;
    let raw_token = token_json["token"].as_str().unwrap().to_string();

    let claim_res = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/claim")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "token": raw_token,
                        "email": format!("claimed-assisted-{unique}@demo.invalid"),
                        "password": "claimed-demo-password-1234"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(claim_res.status(), StatusCode::OK);
}
