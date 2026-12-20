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

async fn seed_council_cookie(pool: &PgPool, app: &axum::Router, email: &str) -> String {
    let pw = "council-demo-password-1234";
    let pw_hash = hash_password(pw).unwrap();
    sqlx::query(
        r#"
        INSERT INTO users (email, password_hash, display_name, role)
        VALUES ($1, $2, 'Council Reviewer (fictional)', 'council')
        "#,
    )
    .bind(email)
    .bind(&pw_hash)
    .execute(pool)
    .await
    .unwrap();

    let login_body = json!({ "email": email, "password": pw }).to_string();
    let login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(login_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_res.status(), StatusCode::OK);
    extract_session_cookie(login_res.headers()).expect("council cookie")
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
                        "password": "creative-demo-password-1234",
                        "displayName": name
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    extract_session_cookie(res.headers()).expect("creative cookie")
}

fn intake_json(name: &str, channel: &str, opted_in: bool) -> Value {
    json!({
        "displayName": name,
        "legalName": format!("{name} Legal"),
        "domain": "Visual Arts",
        "subsector": "Painting",
        "practice": "Community mural painting",
        "skills": ["mural painting", "acrylics"],
        "generalLocation": "Demo District Central (fictional)",
        "interests": ["exhibitions"],
        "followupMode": "own_channel",
        "followupChannel": channel,
        "evidenceItems": [
            {
                "id": "ev-1",
                "kind": "sample",
                "label": "Market wall mural (fictional)",
                "summary": "Public mural painted with neighborhood youth.",
                "approvedForPublic": true
            }
        ],
        "acknowledgedInfoUse": true,
        "optedIn": opted_in
    })
}

#[tokio::test]
async fn council_review_public_approval_duplicate_link_and_human_review_flow() {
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
    let council_cookie =
        seed_council_cookie(&pool, &app, &format!("council-{unique}@demo.invalid")).await;
    let email_a = format!("mural-a-{unique}@demo.invalid");
    let email_b = format!("mural-b-{unique}@demo.invalid");
    let email_c = format!("mural-c-{unique}@demo.invalid");
    let name_a = format!("Muralist {unique}");
    let cookie_a = signup_creative(&app, &email_a, &name_a).await;
    let cookie_b = signup_creative(&app, &email_b, &name_a).await;
    let cookie_c = signup_creative(&app, &email_c, "Declined Artist").await;

    // 1. Non-council role gets 403 on council queue
    let forbidden_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/queue")
                .header(header::COOKIE, &cookie_a)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden_res.status(), StatusCode::FORBIDDEN);

    // Create primary record (A) opted in, and duplicate-flagged record (B)
    let body_a = intake_json(&name_a, &email_a, true).to_string();
    let rec_a_res = app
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
    assert_eq!(rec_a_res.status(), StatusCode::CREATED);
    let rec_a = read_json(rec_a_res.into_body()).await;
    let rec_a_id = Uuid::parse_str(rec_a["id"].as_str().unwrap()).unwrap();

    let body_b = intake_json(&name_a, &email_b, true).to_string();
    let rec_b_res = app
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
    assert_eq!(rec_b_res.status(), StatusCode::CREATED);
    let rec_b = read_json(rec_b_res.into_body()).await;
    let rec_b_id = Uuid::parse_str(rec_b["id"].as_str().unwrap()).unwrap();
    assert_eq!(rec_b["duplicateFlag"], true);

    // 2. Cannot approve directly from received -> 409
    let approve_early = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{rec_a_id}/approve"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(json!({}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approve_early.status(), StatusCode::CONFLICT);

    // 3. Start review -> request changes -> creative resubmits -> start review -> approve with separate public changes
    let start_1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{rec_a_id}/start-review"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(start_1.status(), StatusCode::OK);

    let changes_body = json!({ "reason": "Clarify mural dimensions." }).to_string();
    let req_changes = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!(
                    "/api/v1/council/records/{rec_a_id}/request-changes"
                ))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(changes_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(req_changes.status(), StatusCode::OK);

    let mut resubmit_body = intake_json(&name_a, &email_a, true);
    resubmit_body["practice"] = json!("Community mural painting (large-scale)");
    let resubmit = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/records/{rec_a_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_a)
                .body(Body::from(resubmit_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resubmit.status(), StatusCode::OK);

    let start_2 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{rec_a_id}/start-review"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(start_2.status(), StatusCode::OK);

    let approve_sep = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{rec_a_id}/approve"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(
                    json!({
                        "approvePublicContent": false,
                        "publicChangesReason": "Shorten public bio before listing."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approve_sep.status(), StatusCode::OK);
    let verified_a = read_json(approve_sep.into_body()).await;
    assert_eq!(verified_a["appState"], "verified");
    assert_eq!(verified_a["isListed"], false);
    assert_eq!(verified_a["publicReviewState"], "changes_needed");

    let pub_approve = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{rec_a_id}/public-review"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(json!({ "decision": "approve" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_approve.status(), StatusCode::OK);
    let listed_a = read_json(pub_approve.into_body()).await;
    assert_eq!(listed_a["isListed"], true);
    assert_eq!(listed_a["publicReviewState"], "approved");

    // 4. Duplicate B cannot be approved while flagged; linking to A preserves both and blocks verifying B
    let start_b = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{rec_b_id}/start-review"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(start_b.status(), StatusCode::OK);

    let approve_dup_blocked = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{rec_b_id}/approve"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(json!({}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approve_dup_blocked.status(), StatusCode::CONFLICT);

    let link_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!(
                    "/api/v1/council/records/{rec_b_id}/resolve-duplicate"
                ))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(
                    json!({
                        "resolution": "link_to_existing",
                        "targetRecordId": rec_a_id,
                        "reason": "Confirmed duplicate submission for same artist."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(link_res.status(), StatusCode::OK);

    // Linked alias still cannot be verified separately
    let approve_alias_blocked = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{rec_b_id}/approve"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(json!({}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(approve_alias_blocked.status(), StatusCode::CONFLICT);

    // Detail on A includes separately stored linkedRecords
    let detail_a = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/council/records/{rec_a_id}"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(detail_a.status(), StatusCode::OK);
    let detail_a_json = read_json(detail_a.into_body()).await;
    assert_eq!(detail_a_json["linkedRecords"].as_array().unwrap().len(), 1);

    // 5. Decline -> creative opens human_review case -> council resolves with reopen_review -> under_review
    let body_c = intake_json(&format!("Declined {unique}"), &email_c, false).to_string();
    let rec_c_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/records")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_c)
                .body(Body::from(body_c))
                .unwrap(),
        )
        .await
        .unwrap();
    let rec_c = read_json(rec_c_res.into_body()).await;
    let rec_c_id = Uuid::parse_str(rec_c["id"].as_str().unwrap()).unwrap();

    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{rec_c_id}/start-review"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    let decline_body = json!({ "reason": "Insufficient practice evidence." }).to_string();
    let decline_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/records/{rec_c_id}/decline"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(decline_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(decline_res.status(), StatusCode::OK);

    let hr_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/records/{rec_c_id}/cases"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie_c)
                .body(Body::from(
                    json!({
                        "kind": "human_review",
                        "reason": "Added community showcase reference."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hr_res.status(), StatusCode::CREATED);
    let hr_case = read_json(hr_res.into_body()).await;
    let case_id = Uuid::parse_str(hr_case["id"].as_str().unwrap()).unwrap();

    let resolve_res = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/cases/{case_id}/resolve"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(
                    json!({
                        "outcome": "reopen_review",
                        "resolutionNote": "Reopening after reviewing community showcase reference."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resolve_res.status(), StatusCode::OK);
    let resolved_json = read_json(resolve_res.into_body()).await;
    assert_eq!(resolved_json["record"]["appState"], "under_review");
    assert_eq!(resolved_json["cases"][0]["state"], "resolved");
}
