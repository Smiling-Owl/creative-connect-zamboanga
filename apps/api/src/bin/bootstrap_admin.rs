#![forbid(unsafe_code)]

//! Idempotent production bootstrap CLI for creating the initial council administrator
//! and optional initial site without seeding any fictional demo data.

use std::env;

use junto_api::auth::{hash_password, normalize_email};
use junto_api::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

fn required_env(key: &str) -> Result<String, Box<dyn std::error::Error>> {
    let val = env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("Missing required environment variable: {key}"))?;
    Ok(val)
}

fn optional_env(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = dotenvy::dotenv();

    let database_url = required_env("DATABASE_URL")?;
    let raw_email = required_env("ADMIN_EMAIL")?;
    let email = normalize_email(&raw_email)
        .map_err(|err| format!("Invalid ADMIN_EMAIL ({raw_email}): {err:?}"))?;

    let password = env::var("ADMIN_PASSWORD")
        .map_err(|_| "Missing required environment variable: ADMIN_PASSWORD")?;
    if password.chars().count() < 12 {
        return Err("ADMIN_PASSWORD must be at least 12 characters long.".into());
    }

    let display_name =
        optional_env("ADMIN_DISPLAY_NAME").unwrap_or_else(|| "Council Administrator".to_string());
    let initial_site_code = optional_env("INITIAL_SITE_CODE");
    let initial_site_name = optional_env("INITIAL_SITE_NAME");
    let initial_site_kind =
        optional_env("INITIAL_SITE_KIND").unwrap_or_else(|| "council_office".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    let mut tx = pool.begin().await?;

    let existing_id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(&mut *tx)
        .await?;

    if let Some(id) = existing_id {
        println!("Council administrator {email} already exists (id: {id}); leaving unchanged.");
        tx.rollback().await?;
        return Ok(());
    }

    let password_hash =
        hash_password(&password).map_err(|err| format!("Failed to hash password: {err:?}"))?;
    let admin_id = Uuid::new_v4();

    sqlx::query(
        r#"
        INSERT INTO users (id, email, password_hash, display_name, role, site_id)
        VALUES ($1, $2, $3, $4, 'council', NULL)
        "#,
    )
    .bind(admin_id)
    .bind(&email)
    .bind(&password_hash)
    .bind(&display_name)
    .execute(&mut *tx)
    .await?;

    if let Some(site_code) = initial_site_code {
        let site_name = initial_site_name.unwrap_or_else(|| site_code.clone());
        let site_id = Uuid::new_v4();
        sqlx::query(
            r#"
            INSERT INTO sites (id, code, name, kind)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (code) DO NOTHING
            "#,
        )
        .bind(site_id)
        .bind(&site_code)
        .bind(&site_name)
        .bind(&initial_site_kind)
        .execute(&mut *tx)
        .await?;
    }

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(admin_id),
            actor_role: "council",
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: admin_id,
            action: "admin_bootstrapped",
            from_state: None,
            to_state: Some("active"),
            reason: None,
        },
    )
    .await
    .map_err(|err| format!("Failed to append audit event: {err:?}"))?;

    tx.commit().await?;
    println!("Bootstrapped council administrator {email} (id: {admin_id}).");

    Ok(())
}
