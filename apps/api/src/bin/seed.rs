#![forbid(unsafe_code)]

//! Idempotent local development and test seeder for JUNTO (Creative Connect Zamboanga).
//!
//! All seeded sites, people, records, and opportunities are strictly fictional adults and places
//! using `.invalid` email addresses. Never seed real people, organizations, or credentials.
//!
//! Local development password for all seeded accounts:
//! `junto-demo-password-2026`
//!
//! Seeded demo claim token for Mika's unlinked assisted record:
//! `junto-demo-claim-mika-0001`

use chrono::{Duration, NaiveDate, Utc};
use junto_api::auth::{hash_password, hash_token};
use junto_api::config::Config;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

const DEV_DEMO_PASSWORD: &str = "junto-demo-password-2026";
const DEV_MIKA_CLAIM_TOKEN: &str = "junto-demo-claim-mika-0001";

const SITE_A_ID: &str = "11111111-1111-4111-8111-111111111101";
const SITE_B_ID: &str = "11111111-1111-4111-8111-111111111102";

const USER_JUN_ID: &str = "22222222-2222-4222-8222-222222222201";
const USER_RHEA_ID: &str = "22222222-2222-4222-8222-222222222202";
const USER_COORD_A_ID: &str = "22222222-2222-4222-8222-222222222203";
const USER_COORD_B_ID: &str = "22222222-2222-4222-8222-222222222204";
const USER_COUNCIL_ID: &str = "22222222-2222-4222-8222-222222222205";

const RECORD_JUN_ID: &str = "33333333-3333-4333-8333-333333333301";
const RECORD_RHEA_ID: &str = "33333333-3333-4333-8333-333333333302";
const RECORD_MIKA_ID: &str = "33333333-3333-4333-8333-333333333303";

const CLAIM_MIKA_ID: &str = "44444444-4444-4444-8444-444444444401";

const OPP_WORKSHOP_ID: &str = "55555555-5555-4555-8555-555555555501";
const OPP_SHOWCASE_ID: &str = "55555555-5555-4555-8555-555555555502";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env()?;

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&cfg.database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    let site_a = Uuid::parse_str(SITE_A_ID)?;
    let site_b = Uuid::parse_str(SITE_B_ID)?;
    let jun_id = Uuid::parse_str(USER_JUN_ID)?;
    let rhea_id = Uuid::parse_str(USER_RHEA_ID)?;
    let coord_a_id = Uuid::parse_str(USER_COORD_A_ID)?;
    let coord_b_id = Uuid::parse_str(USER_COORD_B_ID)?;
    let council_id = Uuid::parse_str(USER_COUNCIL_ID)?;
    let record_jun_id = Uuid::parse_str(RECORD_JUN_ID)?;
    let record_rhea_id = Uuid::parse_str(RECORD_RHEA_ID)?;
    let record_mika_id = Uuid::parse_str(RECORD_MIKA_ID)?;
    let claim_mika_id = Uuid::parse_str(CLAIM_MIKA_ID)?;
    let opp_workshop_id = Uuid::parse_str(OPP_WORKSHOP_ID)?;
    let opp_showcase_id = Uuid::parse_str(OPP_SHOWCASE_ID)?;

    let password_hash = hash_password(DEV_DEMO_PASSWORD)?;
    let mika_claim_hash = hash_token(DEV_MIKA_CLAIM_TOKEN);

    let mut tx = pool.begin().await?;

    // 1. Fictional baseline sites
    for (id, code, name, kind) in [
        (
            site_a,
            "SITE-A",
            "Demo Site A — Barangay Hall (fictional)",
            "barangay_hall",
        ),
        (
            site_b,
            "SITE-B",
            "Demo Site B — Community School Hub (fictional)",
            "school",
        ),
    ] {
        sqlx::query(
            r#"
            INSERT INTO sites (id, code, name, kind)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (code) DO NOTHING
            "#,
        )
        .bind(id)
        .bind(code)
        .bind(name)
        .bind(kind)
        .execute(&mut *tx)
        .await?;
    }

    // 2. Fictional adult demo accounts
    let users: [(Uuid, &str, &str, &str, Option<Uuid>); 5] = [
        (
            jun_id,
            "jun@demo.invalid",
            "Jun Reyes (fictional)",
            "creative",
            None,
        ),
        (
            rhea_id,
            "rhea@demo.invalid",
            "Rhea Santos (fictional)",
            "creative",
            None,
        ),
        (
            coord_a_id,
            "coord-a@demo.invalid",
            "Mateo Cruz — Site A Coordinator (fictional)",
            "coordinator",
            Some(site_a),
        ),
        (
            coord_b_id,
            "coord-b@demo.invalid",
            "Carla Dizon — Site B Coordinator (fictional)",
            "coordinator",
            Some(site_b),
        ),
        (
            council_id,
            "council@demo.invalid",
            "Elena Navarro — Council Admin (fictional)",
            "council",
            None,
        ),
    ];

    for (id, email, display_name, role, site_id) in users {
        sqlx::query(
            r#"
            INSERT INTO users (id, email, password_hash, display_name, role, site_id)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (email) DO NOTHING
            "#,
        )
        .bind(id)
        .bind(email)
        .bind(&password_hash)
        .bind(display_name)
        .bind(role)
        .bind(site_id)
        .execute(&mut *tx)
        .await?;
    }

    // 3. Creative records: Jun (verified + public), Rhea (received + private), Mika (unlinked assisted)
    let jun_evidence = json!([
        {
            "id": "ev-jun-1",
            "kind": "sample",
            "label": "Handwoven textile patterns (fictional sample)",
            "summary": "Natural-dyed woven table runners and wall hangings produced in Demo District East.",
            "approvedForPublic": true
        }
    ]);
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, council_reference, display_name, legal_name,
            domain, subsector, practice, skills, general_location, interests,
            followup_mode, followup_channel, evidence_items,
            intake_source, acknowledged_info_use, account_state,
            app_state, opted_in, public_review_state
        )
        VALUES (
            $1, $2, 'CCZ-DEMO-0001', 'Jun Reyes (fictional)', 'Junberto Reyes (fictional)',
            'Traditional Cultural Expressions', 'Arts and crafts',
            'Handloom textile weaving and natural-dye craft',
            '["handloom weaving", "natural dyeing", "pattern design"]'::jsonb,
            'Demo District East (fictional)',
            '["craft fairs", "material grants"]'::jsonb,
            'own_channel', 'jun@demo.invalid', $3,
            'self_service', true, 'active',
            'verified', true, 'approved'
        )
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(record_jun_id)
    .bind(jun_id)
    .bind(jun_evidence)
    .execute(&mut *tx)
    .await?;

    let rhea_evidence = json!([
        {
            "id": "ev-rhea-1",
            "kind": "link",
            "label": "Community poster series (fictional)",
            "summary": "Event posters and typography work for local neighborhood workshops.",
            "approvedForPublic": false
        }
    ]);
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, council_reference, display_name, legal_name,
            domain, subsector, practice, skills, general_location, interests,
            followup_mode, followup_channel, evidence_items,
            intake_source, acknowledged_info_use, account_state,
            app_state, opted_in, public_review_state
        )
        VALUES (
            $1, $2, 'CCZ-DEMO-0002', 'Rhea Santos (fictional)', 'Rhea Marie Santos (fictional)',
            'Design', 'Graphic and image design',
            'Community poster illustration and print layout',
            '["poster design", "print layout", "illustration"]'::jsonb,
            'Demo District West (fictional)',
            '["design mentorship", "print workshops"]'::jsonb,
            'own_channel', 'rhea@demo.invalid', $3,
            'self_service', true, 'active',
            'received', false, 'not_submitted'
        )
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(record_rhea_id)
    .bind(rhea_id)
    .bind(rhea_evidence)
    .execute(&mut *tx)
    .await?;

    let mika_evidence = json!([
        {
            "id": "ev-mika-1",
            "kind": "assisted_description",
            "label": "Acoustic folk ensemble performances (fictional)",
            "summary": "Coordinator-recorded description of Mika's community stage performances at Demo Site A.",
            "approvedForPublic": true
        }
    ]);
    sqlx::query(
        r#"
        INSERT INTO creative_records (
            id, user_id, council_reference, display_name, legal_name,
            domain, subsector, practice, skills, general_location, interests,
            followup_mode, followup_coordinator_id, evidence_items,
            intake_source, intake_site_id, intake_coordinator_id,
            acknowledged_info_use, account_state,
            app_state, opted_in, public_review_state
        )
        VALUES (
            $1, NULL, 'CCZ-DEMO-0003', 'Mika Villanueva (fictional)', 'Mikaela Villanueva (fictional)',
            'Performing Arts', 'Live music',
            'Acoustic percussion and community folk performance',
            '["acoustic percussion", "live arrangement", "choral facilitation"]'::jsonb,
            'Demo Site A Area (fictional)',
            '["stage showcases", "sound workshops"]'::jsonb,
            'coordinator_mediated', $2, $3,
            'assisted', $4, $2,
            true, 'invited',
            'verified', false, 'not_submitted'
        )
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(record_mika_id)
    .bind(coord_a_id)
    .bind(mika_evidence)
    .bind(site_a)
    .execute(&mut *tx)
    .await?;

    // 4. Mika's single-use claim token (30-day expiry)
    let claim_expires_at = Utc::now() + Duration::days(30);
    sqlx::query(
        r#"
        INSERT INTO claim_tokens (id, creative_record_id, token_hash, issued_by_user_id, expires_at)
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (token_hash) DO NOTHING
        "#,
    )
    .bind(claim_mika_id)
    .bind(record_mika_id)
    .bind(&mika_claim_hash)
    .bind(coord_a_id)
    .bind(claim_expires_at)
    .execute(&mut *tx)
    .await?;

    // 5. Fictional sample opportunities
    let workshop_deadline = NaiveDate::from_ymd_opt(2027, 6, 30).expect("valid date");
    let showcase_deadline = NaiveDate::from_ymd_opt(2027, 8, 15).expect("valid date");

    sqlx::query(
        r#"
        INSERT INTO opportunities (
            id, title, kind, provider_name, description, eligibility, cost,
            capacity, deadline_date, delivery_location, owner_name,
            next_step, contact_route, state, created_by_user_id
        )
        VALUES (
            $1,
            'Community Craft Documentation Workshop (fictional)',
            'workshop',
            'Demo Cultural Guild (fictional)',
            'Hands-on session on photographing and describing creative work for council portfolios using mobile phones.',
            'Open to verified creatives across all RA 11904 domains.',
            'Free (materials provided)',
            12,
            $2,
            'Demo Site A — Barangay Hall (fictional)',
            'Elena Navarro — Council Admin (fictional)',
            'Express interest in JUNTO; council confirms seats before the session.',
            'Council desk placeholder (demo-contact@demo.invalid)',
            'published',
            $3
        )
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(opp_workshop_id)
    .bind(workshop_deadline)
    .bind(council_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO opportunities (
            id, title, kind, provider_name, description, eligibility, cost,
            capacity, deadline_date, delivery_location, owner_name,
            next_step, contact_route, state, created_by_user_id
        )
        VALUES (
            $1,
            'Coastal Heritage Showcase & Craft Fair (fictional)',
            'showcase',
            'Demo Civic Arts Collective (fictional)',
            'Two-day public exhibition featuring local crafts, visual art, and acoustic performances.',
            'Verified creatives in Traditional Cultural Expressions, Visual Arts, or Performing Arts.',
            'Free exhibitor table',
            8,
            $2,
            'Demo Site B — Community School Hub (fictional)',
            'Elena Navarro — Council Admin (fictional)',
            'Council reviews interest and sends setup schedule upon confirmation.',
            'Council desk placeholder (demo-contact@demo.invalid)',
            'published',
            $3
        )
        ON CONFLICT (id) DO NOTHING
        "#,
    )
    .bind(opp_showcase_id)
    .bind(showcase_deadline)
    .bind(council_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    println!("JUNTO dev seed complete (idempotent).");
    println!("Fictional demo accounts (password: {DEV_DEMO_PASSWORD}):");
    println!("  - jun@demo.invalid     (creative)");
    println!("  - rhea@demo.invalid    (creative)");
    println!("  - coord-a@demo.invalid (coordinator, SITE-A)");
    println!("  - coord-b@demo.invalid (coordinator, SITE-B)");
    println!("  - council@demo.invalid (council)");
    println!("Mika unlinked assisted record claim token: {DEV_MIKA_CLAIM_TOKEN}");

    Ok(())
}
