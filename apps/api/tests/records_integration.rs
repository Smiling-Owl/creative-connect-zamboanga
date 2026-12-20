#![forbid(unsafe_code)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use junto_api::auth::SESSION_COOKIE_NAME;
use junto_api::domain::records::{public_content_fingerprint, EvidenceItem};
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

async fn signup_creative(app: &axum::Router, email: &str, name: &str) -> String {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/signup")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": email,
                        "password": "demo-password-1234",
                        "displayName": name
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    extract_session_cookie(res.headers()).expect("session cookie")
}

fn sample_intake(display_name: &str, channel: &str) -> Value {
    json!({
        "displayName": display_name,
        "legalName": format!("{display_name} Legal"),
        "domain": "Traditional Cultural Expressions",
        "subsector": "Arts and crafts",
        "practice": "Handloom textile weaving",
        "skills": ["handloom weaving", "natural dyeing"],
        "generalLocation": "Demo District East (fictional)",
        "interests": ["workshops"],
        "followupMode": "own_channel",
        "followupChannel": channel,
        "evidenceItems": [
            {
                "id": "ev-1",
                "kind": "sample",
                "label": "Woven runner (fictional)",
                "summary": "Natural-dyed cotton table runner.",
                "approvedForPublic": true
            }
        ],
        "acknowledgedInfoUse": true,
        "optedIn": false
    })
}

#[tokio::test]
async fn intake_duplicate_detection_correction_and_visibility_flow() {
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
    let shared_name = format!("Artist {unique}");
    let email_a = format!("artist-a-{unique}@demo.invalid");
    let email_b = format!("artist-b-{unique}@demo.invalid");

    let cookie_a = signup_creative(&app, &email_a, &shared_name).await;
    let cookie_b = signup_creative(&app, &email_b, &shared_name).await;

    let body_a = sample_intake(&shared_name, &email_a).to_string();
    let body_b = sample_intake(&shared_name, &email_b).to_string();

    // 1. Self-service intake creates CCZ-XXXX
    let create_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/records")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(body_a.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let rec_a = read_json(create_res.into_body()).await;
    let rec_a_id = Uuid::parse_str(rec_a["id"].as_str().unwrap()).unwrap();
    let council_ref = rec_a["councilReference"].as_str().unwrap().to_string();
    assert!(council_ref.starts_with("CCZ-"));
    assert_eq!(rec_a["appState"], "received");
    assert_eq!(rec_a["duplicateFlag"], false);

    // 2. Second record for same creative -> 409
    let second_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/records")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(body_a))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(second_res.status(), StatusCode::CONFLICT);

    // 3. Another creative with matching display_name + location -> duplicateFlag = true
    let dup_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/records")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_b)
                .body(Body::from(body_b))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_res.status(), StatusCode::CREATED);
    let rec_b = read_json(dup_res.into_body()).await;
    assert_eq!(rec_b["duplicateFlag"], true);

    // 4. Correction on changes_requested returns to received with same ref and version + 1
    sqlx::query("UPDATE creative_records SET app_state = 'changes_requested' WHERE id = $1")
        .bind(rec_a_id)
        .execute(&pool)
        .await
        .unwrap();

    let mut correction_body = sample_intake(&shared_name, &email_a);
    correction_body["practice"] = json!("Updated handloom textile weaving");
    correction_body["baseVersion"] = json!(1);

    let patch_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/records/{rec_a_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(correction_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(patch_res.status(), StatusCode::OK);
    let updated = read_json(patch_res.into_body()).await;
    assert_eq!(updated["appState"], "received");
    assert_eq!(updated["councilReference"], council_ref);
    assert_eq!(updated["version"], 2);

    // 5. Verified + approved + opted_in: contact-only edit keeps listing active;
    //    substantive/public edit sets updatePending = true and hides listing while staying verified;
    //    opt-out unlists immediately.
    let fp = public_content_fingerprint(
        &shared_name,
        "Traditional Cultural Expressions",
        "Arts and crafts",
        "Updated handloom textile weaving",
        &["handloom weaving".to_string(), "natural dyeing".to_string()],
        "Demo District East (fictional)",
        &[EvidenceItem {
            id: "ev-1".to_string(),
            kind: "sample".to_string(),
            label: "Woven runner (fictional)".to_string(),
            summary: "Natural-dyed cotton table runner.".to_string(),
            approved_for_public: true,
        }],
    );

    sqlx::query(
        r#"
        UPDATE creative_records
        SET app_state = 'verified',
            opted_in = true,
            public_review_state = 'approved',
            approved_public_fingerprint = $2
        WHERE id = $1
        "#,
    )
    .bind(rec_a_id)
    .bind(&fp)
    .execute(&pool)
    .await
    .unwrap();

    // Contact-only edit keeps isListed = true and updatePending = false
    let mut contact_only = correction_body.clone();
    contact_only.as_object_mut().unwrap().remove("optedIn");
    contact_only["followupChannel"] = json!(format!("new-contact-{unique}@demo.invalid"));
    contact_only["baseVersion"] = json!(2);
    let contact_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/records/{rec_a_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(contact_only.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(contact_res.status(), StatusCode::OK);
    let contact_json = read_json(contact_res.into_body()).await;
    assert_eq!(contact_json["appState"], "verified");
    assert_eq!(contact_json["updatePending"], false);
    assert_eq!(contact_json["isListed"], true);

    // Visibility opt-out unlists immediately
    let vis_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/records/{rec_a_id}/visibility"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(json!({ "optedIn": false }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(vis_res.status(), StatusCode::OK);
    let vis_json = read_json(vis_res.into_body()).await;
    assert_eq!(vis_json["optedIn"], false);
    assert_eq!(vis_json["isListed"], false);

    // Opt back in, then make substantive public edit -> updatePending = true, isListed = false
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/records/{rec_a_id}/visibility"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(json!({ "optedIn": true }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    let mut public_edit = contact_only;
    public_edit["practice"] = json!("Changed public craft description");
    public_edit["baseVersion"] = json!(3);
    let pub_edit_res = app
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/records/{rec_a_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(public_edit.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_edit_res.status(), StatusCode::OK);
    let pub_edit_json = read_json(pub_edit_res.into_body()).await;
    assert_eq!(pub_edit_json["appState"], "verified");
    assert_eq!(pub_edit_json["updatePending"], true);
    assert_eq!(pub_edit_json["publicReviewState"], "pending");
    assert_eq!(pub_edit_json["isListed"], false);
}

#[tokio::test]
async fn human_review_and_withdrawal_cases_enforce_invariants() {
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
    let email = format!("cases-{unique}@demo.invalid");
    let cookie = signup_creative(&app, &email, "Case Tester").await;

    let create_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/records")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(sample_intake("Case Tester", &email).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let rec = read_json(create_res.into_body()).await;
    let record_id = Uuid::parse_str(rec["id"].as_str().unwrap()).unwrap();

    // Mark record declined and opted_in = true to test both human_review and withdrawal
    sqlx::query(
        "UPDATE creative_records SET app_state = 'declined', opted_in = true WHERE id = $1",
    )
    .bind(record_id)
    .execute(&pool)
    .await
    .unwrap();

    // First human_review case -> 201
    let hr_1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/records/{record_id}/cases"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    json!({
                        "kind": "human_review",
                        "reason": "Requesting council reconsideration with additional context."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hr_1.status(), StatusCode::CREATED);

    // Second open human_review case -> 409
    let hr_2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/records/{record_id}/cases"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    json!({
                        "kind": "human_review",
                        "reason": "Duplicate request."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hr_2.status(), StatusCode::CONFLICT);

    // Withdrawal case immediately sets opted_in = false
    let withdraw = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/records/{record_id}/cases"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    json!({
                        "kind": "withdrawal",
                        "reason": "Please remove my listing and withdraw my application."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(withdraw.status(), StatusCode::CREATED);

    // GET /api/v1/records/me reflects optedIn = false, cases, and history
    let me_res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/records/me")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(me_res.status(), StatusCode::OK);
    let home = read_json(me_res.into_body()).await;
    assert_eq!(home["record"]["optedIn"], false);
    assert_eq!(home["cases"].as_array().unwrap().len(), 2);
    assert!(home["history"].as_array().unwrap().len() >= 3);
}
