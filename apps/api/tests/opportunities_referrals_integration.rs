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

fn opportunity_payload(title: &str, capacity: i32, cost: &str) -> Value {
    json!({
        "title": title,
        "kind": "workshop",
        "providerName": "Demo Guild (fictional)",
        "description": "Practical craft workshop for verified creatives.",
        "eligibility": "Verified creatives across all domains.",
        "cost": cost,
        "capacity": capacity,
        "deadlineDate": "2027-10-15",
        "deliveryLocation": "Demo Site A Hall (fictional)",
        "ownerName": "Demo Council Admin (fictional)",
        "nextStep": "Council confirms seats after acceptance.",
        "contactRoute": "demo-contact@demo.invalid"
    })
}

#[tokio::test]
async fn opportunities_referrals_capacity_material_edit_and_cancel_cascade() {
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

    // Seed council, site + coordinator, and two verified creatives (one private assisted, one self-service)
    let site_id = Uuid::new_v4();
    let council_id = Uuid::new_v4();
    let coord_id = Uuid::new_v4();
    let creative_1_id = Uuid::new_v4();
    let creative_2_id = Uuid::new_v4();
    let rec_1_id = Uuid::new_v4();
    let rec_2_id = Uuid::new_v4();

    sqlx::query("INSERT INTO sites (id, code, name, kind) VALUES ($1, $2, 'Demo Site', 'school')")
        .bind(site_id)
        .bind(format!("OPP-SITE-{unique}"))
        .execute(&pool)
        .await
        .unwrap();

    let council_email = format!("opp-council-{unique}@demo.invalid");
    let coord_email = format!("opp-coord-{unique}@demo.invalid");
    let c1_email = format!("opp-c1-{unique}@demo.invalid");
    let c2_email = format!("opp-c2-{unique}@demo.invalid");

    for (id, email, role, sid) in [
        (council_id, &council_email, "council", None),
        (coord_id, &coord_email, "coordinator", Some(site_id)),
        (creative_1_id, &c1_email, "creative", None),
        (creative_2_id, &c2_email, "creative", None),
    ] {
        sqlx::query(
            r#"
            INSERT INTO users (id, email, password_hash, display_name, role, site_id)
            VALUES ($1, $2, $3, 'Demo Person (fictional)', $4, $5)
            "#,
        )
        .bind(id)
        .bind(email)
        .bind(&pw_hash)
        .bind(role)
        .bind(sid)
        .execute(&pool)
        .await
        .unwrap();
    }

    // Creative 1: verified, private (opted_in = false), assisted at site_id
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, council_reference, display_name, legal_name, domain, subsector,
            practice, general_location, followup_mode, followup_coordinator_id,
            intake_source, intake_site_id, intake_coordinator_id,
            acknowledged_info_use, account_state, app_state, opted_in
        )
        VALUES (
            $1, $2, $3, 'Private Verified Creative', 'Private Legal',
            'Design', 'Graphic and image design', 'Print layout', 'Demo Area',
            'coordinator_mediated', $4, 'assisted', $5, $4,
            true, 'active', 'verified', false
        )
        "#,
    )
    .bind(rec_1_id)
    .bind(creative_1_id)
    .bind(format!("CCZ-T1-{unique}"))
    .bind(coord_id)
    .bind(site_id)
    .execute(&pool)
    .await
    .unwrap();

    // Creative 2: verified, self-service
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, council_reference, display_name, legal_name, domain, subsector,
            practice, general_location, followup_mode, followup_channel,
            intake_source, acknowledged_info_use, account_state, app_state, opted_in
        )
        VALUES (
            $1, $2, $3, 'Self Verified Creative', 'Self Legal',
            'Visual Arts', 'Painting', 'Oil painting', 'Demo Area',
            'own_channel', $4, 'self_service', true, 'active', 'verified', true
        )
        "#,
    )
    .bind(rec_2_id)
    .bind(creative_2_id)
    .bind(format!("CCZ-T2-{unique}"))
    .bind(&c2_email)
    .execute(&pool)
    .await
    .unwrap();

    let council_cookie = login_user(&app, &council_email, pw).await;
    let coord_cookie = login_user(&app, &coord_email, pw).await;
    let c1_cookie = login_user(&app, &c1_email, pw).await;
    let c2_cookie = login_user(&app, &c2_email, pw).await;

    // 1. Create draft -> publish opportunity with capacity = 1
    let opp_body = opportunity_payload("Capacity-1 Workshop", 1, "Free").to_string();
    let create_opp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/council/opportunities")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(opp_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_opp.status(), StatusCode::CREATED);
    let opp_json = read_json(create_opp.into_body()).await;
    let opp_id = Uuid::parse_str(opp_json["id"].as_str().unwrap()).unwrap();

    let pub_opp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/opportunities/{opp_id}/publish"))
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_opp.status(), StatusCode::OK);

    // 2. Invite private verified creative 1 -> coordinator-relayed accept -> council confirm
    let invite_body = json!({ "creativeRecordId": rec_1_id }).to_string();
    let invite_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/opportunities/{opp_id}/invite"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(invite_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(invite_res.status(), StatusCode::CREATED);
    let ref_1 = read_json(invite_res.into_body()).await;
    let ref_1_id = Uuid::parse_str(ref_1["id"].as_str().unwrap()).unwrap();

    let accept_body = json!({ "decision": "accept" }).to_string();
    let relay_accept = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/referrals/{ref_1_id}/respond"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &coord_cookie)
                .body(Body::from(accept_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(relay_accept.status(), StatusCode::OK);

    // Creative 2 expresses interest while capacity still has 1 free seat (offers do not reserve)
    let c2_interest = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/opportunities/{opp_id}/interest"))
                .header(header::COOKIE, &c2_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(c2_interest.status(), StatusCode::CREATED);
    let ref_2 = read_json(c2_interest.into_body()).await;
    let ref_2_id = Uuid::parse_str(ref_2["id"].as_str().unwrap()).unwrap();

    // Duplicate interest by creative 2 -> 409
    let c2_dup = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/opportunities/{opp_id}/interest"))
                .header(header::COOKIE, &c2_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(c2_dup.status(), StatusCode::CONFLICT);

    // Offer & accept creative 2 as well, then confirm creative 1 -> fills capacity = 1
    let offer_body = json!({ "decision": "offer" }).to_string();
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_2_id}/review"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(offer_body))
                .unwrap(),
        )
        .await
        .unwrap();

    let c2_accept_body = json!({ "decision": "accept" }).to_string();
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/referrals/{ref_2_id}/respond"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &c2_cookie)
                .body(Body::from(c2_accept_body))
                .unwrap(),
        )
        .await
        .unwrap();

    let confirm_body = json!({ "practicalInstructions": "Arrive 9am at Demo Site A." }).to_string();
    let confirm_1 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_1_id}/confirm"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(confirm_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(confirm_1.status(), StatusCode::OK);

    // Confirming creative 2 now fails with 409 because capacity (1) is full
    let confirm_2_full = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_2_id}/confirm"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(confirm_body.clone()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(confirm_2_full.status(), StatusCode::CONFLICT);

    // 3. Material edit (cost changed) reverts confirmed ref_1 back to accepted
    let material_body =
        opportunity_payload("Capacity-1 Workshop", 1, "PHP 100 materials").to_string();
    let mat_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/council/opportunities/{opp_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(material_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mat_res.status(), StatusCode::OK);
    let mat_json = read_json(mat_res.into_body()).await;
    assert_eq!(mat_json["usedPlaces"], 0);

    // Re-confirm ref_1 -> record completed -> creative requests outcome correction -> council corrects
    let reconfirm = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_1_id}/confirm"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(confirm_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reconfirm.status(), StatusCode::OK);

    let outcome_body = json!({ "outcome": "completed" }).to_string();
    let outcome_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_1_id}/outcome"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(outcome_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(outcome_res.status(), StatusCode::OK);

    let corr_req_body = json!({ "reason": "Attended afternoon session only." }).to_string();
    let corr_case = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/referrals/{ref_1_id}/outcome-correction"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &c1_cookie)
                .body(Body::from(corr_req_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(corr_case.status(), StatusCode::CREATED);

    let corr_outcome_body = json!({
        "outcome": "did_not_attend",
        "reason": "Updated after checking attendance sheet."
    })
    .to_string();
    let corr_outcome = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_1_id}/outcome"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(corr_outcome_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(corr_outcome.status(), StatusCode::OK);

    // Increase capacity to 2, confirm ref_2 (usedPlaces = 2), then verify reducing capacity to 1 -> 409
    let cap2_body = opportunity_payload("Capacity-1 Workshop", 2, "PHP 100 materials").to_string();
    let cap2_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/council/opportunities/{opp_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(cap2_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cap2_res.status(), StatusCode::OK);

    let confirm_2_body = json!({ "practicalInstructions": "Arrive 9am Room B." }).to_string();
    let confirm_2_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_2_id}/confirm"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(confirm_2_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(confirm_2_ok.status(), StatusCode::OK);

    let cap1_body = opportunity_payload("Capacity-1 Workshop", 1, "PHP 100 materials").to_string();
    let cap1_blocked = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/council/opportunities/{opp_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(cap1_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cap1_blocked.status(), StatusCode::CONFLICT);

    // 4. Cancel opportunity cascades active ref_2 (confirmed) to cancelled
    let cancel_body = json!({ "reason": "Venue unavailable due to storm." }).to_string();
    let cancel_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/opportunities/{opp_id}/cancel"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(cancel_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cancel_res.status(), StatusCode::OK);

    let ref_2_state: String = sqlx::query_scalar("SELECT state FROM referrals WHERE id = $1")
        .bind(ref_2_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(ref_2_state, "cancelled");
}
