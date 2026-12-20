#![forbid(unsafe_code)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use chrono::NaiveDate;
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

#[tokio::test]
async fn overview_funnel_alias_exclusion_and_notification_privacy_boundaries() {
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

    let site_a = Uuid::new_v4();
    let site_b = Uuid::new_v4();
    let council_id = Uuid::new_v4();
    let coord_a_id = Uuid::new_v4();
    let coord_b_id = Uuid::new_v4();
    let creative_id = Uuid::new_v4();

    for (sid, code) in [
        (site_a, format!("OV-A-{unique}")),
        (site_b, format!("OV-B-{unique}")),
    ] {
        sqlx::query(
            "INSERT INTO sites (id, code, name, kind) VALUES ($1, $2, $2, 'barangay_hall')",
        )
        .bind(sid)
        .bind(code)
        .execute(&pool)
        .await
        .unwrap();
    }

    let council_email = format!("ov-council-{unique}@demo.invalid");
    let coord_a_email = format!("ov-ca-{unique}@demo.invalid");
    let coord_b_email = format!("ov-cb-{unique}@demo.invalid");
    let creative_email = format!("ov-cr-{unique}@demo.invalid");

    for (uid, email, role, sid) in [
        (council_id, &council_email, "council", None),
        (coord_a_id, &coord_a_email, "coordinator", Some(site_a)),
        (coord_b_id, &coord_b_email, "coordinator", Some(site_b)),
        (creative_id, &creative_email, "creative", None),
    ] {
        sqlx::query(
            r#"
            INSERT INTO users (id, email, password_hash, display_name, role, site_id)
            VALUES ($1, $2, $3, 'Demo User (fictional)', $4, $5)
            "#,
        )
        .bind(uid)
        .bind(email)
        .bind(&pw_hash)
        .bind(role)
        .bind(sid)
        .execute(&pool)
        .await
        .unwrap();
    }

    let council_cookie = login_user(&app, &council_email, pw).await;
    let coord_a_cookie = login_user(&app, &coord_a_email, pw).await;
    let coord_b_cookie = login_user(&app, &coord_b_email, pw).await;
    let creative_cookie = login_user(&app, &creative_email, pw).await;

    // 1. Non-council gets 403 on /api/v1/council/overview
    for non_council in [&creative_cookie, &coord_a_cookie] {
        let forbidden = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/api/v1/council/overview")
                    .header(header::COOKIE, non_council)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
    }

    // Snapshot baseline overview before inserting test fixtures
    let base_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/overview")
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(base_res.status(), StatusCode::OK);
    let base = read_json(base_res.into_body()).await;
    let base_total = base["recordsByStatus"]["total"].as_i64().unwrap();
    let base_aliases = base["recordsByStatus"]["linkedAliasesExcluded"]
        .as_i64()
        .unwrap();
    let base_listed = base["directoryCoverage"]["listed"].as_i64().unwrap();
    let base_private = base["directoryCoverage"]["privateVerified"]
        .as_i64()
        .unwrap();
    let base_confirmed = base["referralFunnel"]["confirmed"].as_i64().unwrap();
    let base_attended = base["referralFunnel"]["attended"].as_i64().unwrap();

    // 2. Insert 1 listed verified record, 1 private verified assisted record (site A), and 1 linked alias
    let listed_rec_id = Uuid::new_v4();
    let private_rec_id = Uuid::new_v4();
    let alias_rec_id = Uuid::new_v4();

    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, display_name, legal_name, domain, subsector, practice,
            general_location, followup_mode, followup_channel, intake_source,
            acknowledged_info_use, app_state, opted_in, public_review_state
        )
        VALUES (
            $1, $2, 'Listed Creative', 'Listed Legal', 'Design', 'Architecture', 'Drafting',
            'Demo Area', 'own_channel', $3, 'self_service', true, 'verified', true, 'approved'
        )
        "#,
    )
    .bind(listed_rec_id)
    .bind(creative_id)
    .bind(&creative_email)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, display_name, legal_name, domain, subsector, practice,
            general_location, followup_mode, followup_coordinator_id, intake_source,
            intake_site_id, intake_coordinator_id, acknowledged_info_use,
            app_state, opted_in, public_review_state
        )
        VALUES (
            $1, NULL, 'Private Assisted Creative', 'Private Legal', 'Visual Arts', 'Painting',
            'Murals', 'Demo Site A', 'coordinator_mediated', $2, 'assisted', $3, $2, true,
            'verified', false, 'not_submitted'
        )
        "#,
    )
    .bind(private_rec_id)
    .bind(coord_a_id)
    .bind(site_a)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, display_name, legal_name, domain, subsector, practice,
            general_location, followup_mode, followup_channel, intake_source,
            acknowledged_info_use, app_state, opted_in, duplicate_linked_to_id
        )
        VALUES (
            $1, NULL, 'Linked Alias', 'Alias Legal', 'Design', 'Architecture', 'Drafting',
            'Demo Area', 'own_channel', 'alias@demo.invalid', 'self_service', true,
            'verified', false, $2
        )
        "#,
    )
    .bind(alias_rec_id)
    .bind(listed_rec_id)
    .execute(&pool)
    .await
    .unwrap();

    // 3. Create opportunity + referral -> confirm -> complete -> reverse via outcome_corrected -> re-complete
    let opp_id = Uuid::new_v4();
    let ref_id = Uuid::new_v4();
    let deadline = NaiveDate::from_ymd_opt(2027, 11, 1).expect("valid date");

    sqlx::query(
        r#"
        INSERT INTO opportunities (
            id, title, kind, provider_name, description, eligibility, cost,
            capacity, deadline_date, delivery_location, owner_name,
            next_step, contact_route, state
        )
        VALUES (
            $1, 'Overview Test Workshop', 'workshop', 'Demo Guild', 'Desc', 'Verified',
            'Free', 5, $2, 'Demo Hall', 'Council', 'Apply', 'demo@demo.invalid', 'published'
        )
        "#,
    )
    .bind(opp_id)
    .bind(deadline)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        r#"
        INSERT INTO referrals (id, creative_record_id, opportunity_id, origin, state)
        VALUES ($1, $2, $3, 'invitation', 'accepted')
        "#,
    )
    .bind(ref_id)
    .bind(listed_rec_id)
    .bind(opp_id)
    .execute(&pool)
    .await
    .unwrap();

    // Confirm -> Completed -> Reverse to did_not_attend
    let confirm_body = json!({ "practicalInstructions": "Arrive 9am." }).to_string();
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_id}/confirm"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(confirm_body))
                .unwrap(),
        )
        .await
        .unwrap();

    let comp_body = json!({ "outcome": "completed" }).to_string();
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_id}/outcome"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(comp_body))
                .unwrap(),
        )
        .await
        .unwrap();

    let reverse_body = json!({
        "outcome": "did_not_attend",
        "reason": "Attendance sheet showed absence."
    })
    .to_string();
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_id}/outcome"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(reverse_body))
                .unwrap(),
        )
        .await
        .unwrap();

    // Verify overview: +2 non-alias records, +1 alias excluded, +1 listed, +1 private, +1 confirmed, +0 attended
    let mid_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/overview")
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let mid = read_json(mid_res.into_body()).await;
    assert_eq!(mid["recordsByStatus"]["total"], base_total + 2);
    assert_eq!(
        mid["recordsByStatus"]["linkedAliasesExcluded"],
        base_aliases + 1
    );
    assert_eq!(mid["directoryCoverage"]["listed"], base_listed + 1);
    assert_eq!(
        mid["directoryCoverage"]["privateVerified"],
        base_private + 1
    );
    assert_eq!(mid["referralFunnel"]["confirmed"], base_confirmed + 1);
    assert_eq!(mid["referralFunnel"]["attended"], base_attended);

    // Re-complete via outcome_corrected -> attended increments by +1
    let recomp_body = json!({
        "outcome": "completed",
        "reason": "Confirmed afternoon attendance."
    })
    .to_string();
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/council/referrals/{ref_id}/outcome"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &council_cookie)
                .body(Body::from(recomp_body))
                .unwrap(),
        )
        .await
        .unwrap();

    let after_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/council/overview")
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let after = read_json(after_res.into_body()).await;
    assert_eq!(after["referralFunnel"]["attended"], base_attended + 1);

    // 4. Privacy boundaries on /api/v1/notifications
    // Add council-only events (internal_notes_updated, duplicate_linked) on both listed_rec_id & private_rec_id
    for (rec_id, action) in [
        (listed_rec_id, "internal_notes_updated"),
        (listed_rec_id, "duplicate_linked"),
        (private_rec_id, "internal_notes_updated"),
        (private_rec_id, "duplicate_cleared"),
        (private_rec_id, "coordinator_followup_note"),
    ] {
        sqlx::query(
            r#"
            INSERT INTO audit_events (actor_id, actor_role, entity_type, entity_id, action)
            VALUES ($1, 'council', 'creative_record', $2, $3)
            "#,
        )
        .bind(council_id)
        .bind(rec_id)
        .bind(action)
        .execute(&pool)
        .await
        .unwrap();
    }

    // Creative never sees internal_notes_updated or duplicate_linked
    let cr_notif_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/notifications")
                .header(header::COOKIE, &creative_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cr_notif_res.status(), StatusCode::OK);
    let cr_notif = read_json(cr_notif_res.into_body()).await;
    for item in cr_notif["items"].as_array().unwrap() {
        let act = item["action"].as_str().unwrap();
        assert_ne!(act, "internal_notes_updated");
        assert_ne!(act, "duplicate_linked");
        assert_ne!(act, "duplicate_cleared");
    }

    // Site A coordinator sees coordinator_followup_note, never internal_notes_updated/duplicate_cleared
    let ca_notif_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/notifications")
                .header(header::COOKIE, &coord_a_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let ca_notif = read_json(ca_notif_res.into_body()).await;
    let ca_items = ca_notif["items"].as_array().unwrap();
    assert!(ca_items
        .iter()
        .any(|i| i["action"] == "coordinator_followup_note"));
    for item in ca_items {
        let act = item["action"].as_str().unwrap();
        assert_ne!(act, "internal_notes_updated");
        assert_ne!(act, "duplicate_cleared");
    }

    // Site B coordinator never sees Site A events
    let cb_notif_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/notifications")
                .header(header::COOKIE, &coord_b_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let cb_notif = read_json(cb_notif_res.into_body()).await;
    assert_eq!(cb_notif["items"].as_array().unwrap().len(), 0);

    // Council sees operational activity with /council/... links
    let council_notif_res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/notifications")
                .header(header::COOKIE, &council_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(council_notif_res.status(), StatusCode::OK);
    let council_notif = read_json(council_notif_res.into_body()).await;
    let council_items = council_notif["items"].as_array().unwrap();
    assert!(!council_items.is_empty());
    assert!(council_items
        .iter()
        .all(|i| i["linkPath"].as_str().unwrap().starts_with("/council")));
}
