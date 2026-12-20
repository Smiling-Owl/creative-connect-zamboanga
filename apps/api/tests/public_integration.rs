#![forbid(unsafe_code)]

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use chrono::NaiveDate;
use http_body_util::BodyExt;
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

async fn read_body_text(body: Body) -> String {
    let bytes = body.collect().await.expect("collect body").to_bytes();
    String::from_utf8(bytes.to_vec()).expect("valid utf8")
}

#[tokio::test]
async fn public_directory_enforces_visibility_and_privacy_allowlist() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    let unique = Uuid::new_v4();
    let visible_id = Uuid::new_v4();
    let unverified_id = Uuid::new_v4();
    let opted_out_id = Uuid::new_v4();
    let pending_review_id = Uuid::new_v4();
    let duplicate_alias_id = Uuid::new_v4();

    let secret_legal = format!("PRIVATE-LEGAL-NAME-{unique}");
    let secret_channel = format!("private-{unique}@demo.invalid");
    let secret_notes = format!("COUNCIL-INTERNAL-NOTE-{unique}");
    let secret_evidence = format!("UNAPPROVED-EVIDENCE-SECRET-{unique}");
    let unique_skill = format!("SkillTag-{unique}");

    let evidence_json = json!([
        {
            "id": "ev-public",
            "kind": "sample",
            "label": "Public Loom Piece (fictional)",
            "summary": "Approved work summary for public directory.",
            "approvedForPublic": true
        },
        {
            "id": "ev-private",
            "kind": "sample",
            "label": "Private Draft",
            "summary": secret_evidence,
            "approvedForPublic": false
        }
    ]);

    let skills_json = json!([unique_skill, "natural dyeing"]);

    // 1. Publicly visible record (verified + opted_in + approved + not duplicate alias)
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, display_name, legal_name, domain, subsector, practice,
            skills, general_location, followup_mode, followup_channel,
            evidence_items, intake_source, acknowledged_info_use,
            internal_notes, app_state, opted_in, public_review_state
        )
        VALUES (
            $1, $2, $3, 'Traditional Cultural Expressions', 'Arts and crafts',
            'Handloom textile weaving', $4, 'Demo District East (fictional)',
            'own_channel', $5, $6, 'self_service', true, $7,
            'verified', true, 'approved'
        )
        "#,
    )
    .bind(visible_id)
    .bind(format!("Visible Creative {unique}"))
    .bind(&secret_legal)
    .bind(&skills_json)
    .bind(&secret_channel)
    .bind(&evidence_json)
    .bind(&secret_notes)
    .execute(&pool)
    .await
    .unwrap();

    // 2. Unverified record
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, display_name, legal_name, domain, subsector, practice,
            skills, general_location, followup_mode, followup_channel,
            intake_source, acknowledged_info_use, app_state, opted_in, public_review_state
        )
        VALUES (
            $1, 'Unverified Creative', 'Unverified Legal', 'Design', 'Architecture',
            'Civic drafting', $2, 'Demo Area', 'own_channel', 'unverified@demo.invalid',
            'self_service', true, 'received', true, 'approved'
        )
        "#,
    )
    .bind(unverified_id)
    .bind(&skills_json)
    .execute(&pool)
    .await
    .unwrap();

    // 3. Opted-out record
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, display_name, legal_name, domain, subsector, practice,
            skills, general_location, followup_mode, followup_channel,
            intake_source, acknowledged_info_use, app_state, opted_in, public_review_state
        )
        VALUES (
            $1, 'Opted Out Creative', 'Opted Out Legal', 'Design', 'Architecture',
            'Civic drafting', $2, 'Demo Area', 'own_channel', 'optedout@demo.invalid',
            'self_service', true, 'verified', false, 'approved'
        )
        "#,
    )
    .bind(opted_out_id)
    .bind(&skills_json)
    .execute(&pool)
    .await
    .unwrap();

    // 4. Pending public review record
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, display_name, legal_name, domain, subsector, practice,
            skills, general_location, followup_mode, followup_channel,
            intake_source, acknowledged_info_use, app_state, opted_in, public_review_state
        )
        VALUES (
            $1, 'Pending Review Creative', 'Pending Legal', 'Design', 'Architecture',
            'Civic drafting', $2, 'Demo Area', 'own_channel', 'pending@demo.invalid',
            'self_service', true, 'verified', true, 'pending'
        )
        "#,
    )
    .bind(pending_review_id)
    .bind(&skills_json)
    .execute(&pool)
    .await
    .unwrap();

    // 5. Duplicate-linked alias record
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, display_name, legal_name, domain, subsector, practice,
            skills, general_location, followup_mode, followup_channel,
            intake_source, acknowledged_info_use, app_state, opted_in,
            public_review_state, duplicate_linked_to_id
        )
        VALUES (
            $1, 'Duplicate Alias Creative', 'Alias Legal', 'Design', 'Architecture',
            'Civic drafting', $2, 'Demo Area', 'own_channel', 'alias@demo.invalid',
            'self_service', true, 'verified', true, 'approved', $3
        )
        "#,
    )
    .bind(duplicate_alias_id)
    .bind(&skills_json)
    .bind(visible_id)
    .execute(&pool)
    .await
    .unwrap();

    let app = routes::router(AppState {
        pool,
        cookie_secure: false,
        storage: ObjectStorage::local_temp(),
        rate_limiter: AuthRateLimiter::with_limit(1000),
    });

    // Directory filtered by skill (case-insensitive) returns ONLY visible_id
    let list_uri = format!(
        "/api/v1/public/directory?skill={}",
        unique_skill.to_ascii_lowercase()
    );
    let list_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(&list_uri)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let list_text = read_body_text(list_res.into_body()).await;
    assert!(!list_text.contains("legal_name"));
    assert!(!list_text.contains("legalName"));
    assert!(!list_text.contains("followup_channel"));
    assert!(!list_text.contains("followupChannel"));
    assert!(!list_text.contains("internal_notes"));
    assert!(!list_text.contains("internalNotes"));
    assert!(!list_text.contains(&secret_legal));
    assert!(!list_text.contains(&secret_channel));
    assert!(!list_text.contains(&secret_notes));
    assert!(!list_text.contains(&secret_evidence));

    let list_json: Value = serde_json::from_str(&list_text).unwrap();
    let entries = list_json.as_array().expect("directory array");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["id"], visible_id.to_string());
    assert_eq!(entries[0]["evidence"].as_array().unwrap().len(), 1);

    // Detail endpoint returns 200 for visible_id without private fields
    let detail_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/public/directory/{visible_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(detail_res.status(), StatusCode::OK);
    let detail_text = read_body_text(detail_res.into_body()).await;
    assert!(!detail_text.contains("legalName"));
    assert!(!detail_text.contains("followupChannel"));
    assert!(!detail_text.contains("internalNotes"));
    assert!(!detail_text.contains(&secret_legal));
    assert!(!detail_text.contains(&secret_channel));
    assert!(!detail_text.contains(&secret_notes));
    assert!(!detail_text.contains(&secret_evidence));

    // Non-public records return 404 on detail endpoint
    for hidden_id in [
        unverified_id,
        opted_out_id,
        pending_review_id,
        duplicate_alias_id,
        Uuid::new_v4(),
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(format!("/api/v1/public/directory/{hidden_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    }
}

#[tokio::test]
async fn public_opportunities_hide_drafts_and_guidance_returns_eight_cards() {
    let Some(pool) = setup_test_pool().await else {
        return;
    };

    let published_id = Uuid::new_v4();
    let draft_id = Uuid::new_v4();
    let deadline = NaiveDate::from_ymd_opt(2027, 9, 1).expect("valid date");

    for (id, title, state) in [
        (published_id, "Published Workshop", "published"),
        (draft_id, "Draft Opportunity", "draft"),
    ] {
        sqlx::query(
            r#"
            INSERT INTO opportunities (
                id, title, kind, provider_name, description, eligibility, cost,
                capacity, deadline_date, delivery_location, owner_name,
                next_step, contact_route, state
            )
            VALUES (
                $1, $2, 'workshop', 'Demo Provider (fictional)',
                'Workshop description', 'Verified creatives', 'Free',
                10, $3, 'Demo Site A (fictional)', 'Demo Council (fictional)',
                'Express interest in JUNTO', 'demo-contact@demo.invalid', $4
            )
            "#,
        )
        .bind(id)
        .bind(title)
        .bind(deadline)
        .bind(state)
        .execute(&pool)
        .await
        .unwrap();
    }

    let app = routes::router(AppState {
        pool,
        cookie_secure: false,
        storage: ObjectStorage::local_temp(),
        rate_limiter: AuthRateLimiter::with_limit(1000),
    });

    // List omits draft
    let list_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/public/opportunities")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let list_text = read_body_text(list_res.into_body()).await;
    assert!(list_text.contains(&published_id.to_string()));
    assert!(!list_text.contains(&draft_id.to_string()));

    // Published detail -> 200
    let pub_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/public/opportunities/{published_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_res.status(), StatusCode::OK);

    // Draft detail -> 404
    let draft_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/public/opportunities/{draft_id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(draft_res.status(), StatusCode::NOT_FOUND);

    // Guidance -> 200 with disclaimer and all 8 cards
    let guidance_res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/public/guidance")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(guidance_res.status(), StatusCode::OK);
    let guidance_text = read_body_text(guidance_res.into_body()).await;
    let guidance_json: Value = serde_json::from_str(&guidance_text).unwrap();
    let disclaimer = guidance_json["disclaimer"].as_str().unwrap_or("");
    assert!(!disclaimer.is_empty());
    assert_eq!(guidance_json["topics"].as_array().unwrap().len(), 3);
    assert_eq!(guidance_json["items"].as_array().unwrap().len(), 8);
}
