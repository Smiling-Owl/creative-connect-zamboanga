use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::{Duration, Utc};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::domain::policy::{Actor, Role};
use crate::error::ApiError;
use crate::routes::AppState;

pub const SESSION_COOKIE_NAME: &str = "junto_session";
pub const SESSION_TTL_DAYS: i64 = 30;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    pub id: Uuid,
    pub email: Option<String>,
    pub display_name: String,
    pub role: Role,
    pub site_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct AuthenticatedSession {
    pub session_id: Uuid,
    pub user: AuthUser,
}

impl AuthenticatedSession {
    pub fn actor(&self) -> Actor {
        Actor::authenticated(self.user.id, self.user.role, self.user.site_id)
    }
}

impl FromRequestParts<AppState> for AuthenticatedSession {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let jar = CookieJar::from_request_parts(parts, state)
            .await
            .map_err(|_| ApiError::Unauthorized)?;
        let raw_token = jar
            .get(SESSION_COOKIE_NAME)
            .map(Cookie::value)
            .filter(|v| !v.is_empty())
            .ok_or(ApiError::Unauthorized)?;

        load_active_session(&state.pool, raw_token)
            .await?
            .ok_or(ApiError::Unauthorized)
    }
}

#[derive(Debug, Clone)]
pub struct OptionalSession(pub Option<AuthenticatedSession>);

impl FromRequestParts<AppState> for OptionalSession {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Ok(jar) = CookieJar::from_request_parts(parts, state).await else {
            return Ok(Self(None));
        };
        let Some(raw_token) = jar
            .get(SESSION_COOKIE_NAME)
            .map(Cookie::value)
            .filter(|v| !v.is_empty())
        else {
            return Ok(Self(None));
        };
        match load_active_session(&state.pool, raw_token).await {
            Ok(session) => Ok(Self(session)),
            Err(_) => Ok(Self(None)),
        }
    }
}

#[derive(sqlx::FromRow)]
struct SessionUserRow {
    session_id: Uuid,
    user_id: Uuid,
    email: Option<String>,
    display_name: String,
    role: String,
    site_id: Option<Uuid>,
}

pub async fn load_active_session(
    pool: &PgPool,
    raw_token: &str,
) -> Result<Option<AuthenticatedSession>, ApiError> {
    let token_hash = hash_token(raw_token);
    let row = sqlx::query_as::<_, SessionUserRow>(
        r#"
        SELECT s.id AS session_id,
               u.id AS user_id,
               u.email,
               u.display_name,
               u.role,
               u.site_id
        FROM sessions s
        INNER JOIN users u ON u.id = s.user_id
        WHERE s.token_hash = $1
          AND s.revoked_at IS NULL
          AND s.expires_at > now()
          AND u.is_active = true
        "#,
    )
    .bind(token_hash)
    .fetch_optional(pool)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    let Some(role) = Role::from_db(&row.role) else {
        return Err(ApiError::Internal(format!(
            "unexpected user role in database: {}",
            row.role
        )));
    };

    Ok(Some(AuthenticatedSession {
        session_id: row.session_id,
        user: AuthUser {
            id: row.user_id,
            email: row.email,
            display_name: row.display_name,
            role,
            site_id: row.site_id,
        },
    }))
}

pub fn hash_password(password: &str) -> Result<String, ApiError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| ApiError::Internal(format!("password hashing failed: {err}")))
}

pub fn verify_password(password: &str, password_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(password_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn hash_token(raw_token: &str) -> String {
    let digest = Sha256::digest(raw_token.as_bytes());
    hex::encode(digest)
}

pub fn build_session_cookie(raw_token: String, secure: bool) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE_NAME, raw_token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .max_age(time::Duration::days(SESSION_TTL_DAYS))
        .build()
}

pub fn build_clear_session_cookie(secure: bool) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE_NAME, ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure)
        .build()
}

pub async fn create_session(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    device_label: &str,
) -> Result<(Uuid, String), sqlx::Error> {
    let raw_token = generate_token();
    let token_hash = hash_token(&raw_token);
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);

    let session_id = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO sessions (user_id, token_hash, device_label, expires_at)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(device_label)
    .bind(expires_at)
    .fetch_one(&mut **tx)
    .await?;

    Ok((session_id, raw_token))
}

pub fn normalize_email(raw: &str) -> Result<String, ApiError> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.is_empty()
        || normalized.len() > 254
        || normalized.chars().any(char::is_whitespace)
    {
        return Err(ApiError::BadRequest(
            "Enter a valid email address.".to_string(),
        ));
    }
    let Some((local, domain)) = normalized.split_once('@') else {
        return Err(ApiError::BadRequest(
            "Enter a valid email address.".to_string(),
        ));
    };
    if local.is_empty() || domain.is_empty() || !domain.contains('.') || domain.contains('@') {
        return Err(ApiError::BadRequest(
            "Enter a valid email address.".to_string(),
        ));
    }
    Ok(normalized)
}

pub fn validate_password(password: &str) -> Result<(), ApiError> {
    let len = password.chars().count();
    if !(8..=128).contains(&len) {
        return Err(ApiError::BadRequest(
            "Password must be between 8 and 128 characters.".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_display_name(raw: &str) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 120 {
        return Err(ApiError::BadRequest(
            "Display name must be between 1 and 120 characters.".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn sanitize_device_label(raw: Option<&str>) -> String {
    let trimmed = raw.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        "browser".to_string()
    } else {
        trimmed.chars().take(100).collect()
    }
}

pub fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(
        err,
        sqlx::Error::Database(db_err) if db_err.code().as_deref() == Some("23505")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_verify_password_roundtrip() {
        let hash = hash_password("correct-horse-battery-staple").expect("hash should succeed");
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("correct-horse-battery-staple", &hash));
        assert!(!verify_password("wrong-password", &hash));
    }

    #[test]
    fn token_generation_and_hashing() {
        let token_a = generate_token();
        let token_b = generate_token();
        assert_eq!(token_a.len(), 64);
        assert_ne!(token_a, token_b);
        assert_eq!(hash_token(&token_a).len(), 64);
        assert_eq!(hash_token(&token_a), hash_token(&token_a));
        assert_ne!(hash_token(&token_a), hash_token(&token_b));
    }

    #[test]
    fn validates_email_password_and_display_name() {
        assert_eq!(
            normalize_email("  Jun@Demo.Invalid ").unwrap(),
            "jun@demo.invalid"
        );
        assert!(normalize_email("not-an-email").is_err());
        assert!(normalize_email("a b@demo.invalid").is_err());

        assert!(validate_password("12345678").is_ok());
        assert!(validate_password("short").is_err());

        assert_eq!(validate_display_name("  Jun Reyes ").unwrap(), "Jun Reyes");
        assert!(validate_display_name("   ").is_err());

        assert_eq!(sanitize_device_label(None), "browser");
        assert_eq!(sanitize_device_label(Some("  ")), "browser");
        assert_eq!(sanitize_device_label(Some("Field Tablet")), "Field Tablet");
    }
}
