use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use axum_extra::extract::cookie::{Cookie, CookieJar};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::{
    build_clear_session_cookie, build_session_cookie, create_session, generate_token,
    hash_password, hash_token, is_unique_violation, normalize_email, sanitize_device_label,
    validate_display_name, validate_password, verify_password, AuthUser, AuthenticatedSession,
    SESSION_COOKIE_NAME,
};
use crate::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use crate::domain::policy::{can, Action, Role, Target};
use crate::error::ApiError;
use crate::jobs::{enqueue_job, JOB_SEND_EMAIL};
use crate::routes::AppState;
use crate::security::client_key;

const PASSWORD_RESET_TTL_HOURS: i64 = 1;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/signup", post(signup))
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/logout", post(logout))
        .route("/api/v1/auth/me", get(me))
        .route("/api/v1/auth/sessions", get(list_sessions))
        .route("/api/v1/auth/sessions/{id}", delete(revoke_session))
        .route("/api/v1/auth/claim", post(claim_account))
        .route(
            "/api/v1/auth/accept-staff-invite",
            post(accept_staff_invite),
        )
        .route(
            "/api/v1/auth/password-reset/request",
            post(request_password_reset),
        )
        .route(
            "/api/v1/auth/password-reset/confirm",
            post(confirm_password_reset),
        )
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SignupRequest {
    pub email: String,
    pub password: String,
    pub display_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
    pub device_label: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClaimRequest {
    pub token: String,
    pub email: String,
    pub password: String,
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AcceptStaffInviteRequest {
    pub token: String,
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PasswordResetRequestPayload {
    pub email: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PasswordResetConfirmPayload {
    pub token: String,
    pub new_password: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MessageResponse {
    pub message: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub id: Uuid,
    pub device_label: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub is_current: bool,
}

#[derive(sqlx::FromRow)]
struct UserRow {
    id: Uuid,
    email: Option<String>,
    password_hash: Option<String>,
    display_name: String,
    role: String,
    site_id: Option<Uuid>,
}

impl UserRow {
    fn into_auth_user(self) -> Result<AuthUser, ApiError> {
        let Some(role) = Role::from_db(&self.role) else {
            return Err(ApiError::Internal(format!(
                "unexpected user role in database: {}",
                self.role
            )));
        };
        Ok(AuthUser {
            id: self.id,
            email: self.email,
            display_name: self.display_name,
            role,
            site_id: self.site_id,
        })
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/signup",
    request_body = SignupRequest,
    responses(
        (status = 201, description = "Creative account created and session started", body = AuthUser),
        (status = 400, description = "Invalid signup input", body = crate::error::ErrorBody),
        (status = 409, description = "Email already registered", body = crate::error::ErrorBody)
    )
)]
pub async fn signup(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(req): Json<SignupRequest>,
) -> Result<(StatusCode, CookieJar, Json<AuthUser>), ApiError> {
    if !state.rate_limiter.check(&client_key(&headers)) {
        return Err(ApiError::RateLimited);
    }
    let email = normalize_email(&req.email)?;
    validate_password(&req.password)?;
    let display_name = validate_display_name(&req.display_name)?;
    let password_hash = hash_password(&req.password)?;

    let mut tx = state.pool.begin().await?;

    let row = sqlx::query_as::<_, UserRow>(
        r#"
        INSERT INTO users (email, password_hash, display_name, role)
        VALUES ($1, $2, $3, 'creative')
        RETURNING id, email, password_hash, display_name, role, site_id
        "#,
    )
    .bind(&email)
    .bind(&password_hash)
    .bind(&display_name)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            ApiError::Conflict("An account with this email already exists.".to_string())
        } else {
            ApiError::Database(err)
        }
    })?;

    let auth_user = row.into_auth_user()?;
    let (_session_id, raw_token) = create_session(&mut tx, auth_user.id, "browser").await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(auth_user.id),
            actor_role: auth_user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: auth_user.id,
            action: "account_signed_up",
            from_state: None,
            to_state: Some("active"),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;

    let updated_jar = jar.add(build_session_cookie(raw_token, state.cookie_secure));
    Ok((StatusCode::CREATED, updated_jar, Json(auth_user)))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Signed in and session cookie set", body = AuthUser),
        (status = 401, description = "Invalid credentials", body = crate::error::ErrorBody)
    )
)]
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(req): Json<LoginRequest>,
) -> Result<(CookieJar, Json<AuthUser>), ApiError> {
    if !state.rate_limiter.check(&client_key(&headers)) {
        return Err(ApiError::RateLimited);
    }
    let Ok(email) = normalize_email(&req.email) else {
        return Err(ApiError::Unauthorized);
    };
    if req.password.is_empty() {
        return Err(ApiError::Unauthorized);
    }

    let row = sqlx::query_as::<_, UserRow>(
        r#"
        SELECT id, email, password_hash, display_name, role, site_id
        FROM users
        WHERE lower(email) = $1
          AND is_active = true
        "#,
    )
    .bind(&email)
    .fetch_optional(&state.pool)
    .await?;

    let Some(row) = row else {
        return Err(ApiError::Unauthorized);
    };

    let valid = row
        .password_hash
        .as_deref()
        .is_some_and(|hash| verify_password(&req.password, hash));
    if !valid {
        return Err(ApiError::Unauthorized);
    }

    let device_label = sanitize_device_label(req.device_label.as_deref());
    let auth_user = row.into_auth_user()?;

    let mut tx = state.pool.begin().await?;
    let (session_id, raw_token) = create_session(&mut tx, auth_user.id, &device_label).await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(auth_user.id),
            actor_role: auth_user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Session,
            entity_id: session_id,
            action: "session_created",
            from_state: None,
            to_state: Some("active"),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;

    let updated_jar = jar.add(build_session_cookie(raw_token, state.cookie_secure));
    Ok((updated_jar, Json(auth_user)))
}

#[derive(sqlx::FromRow)]
struct RevokedSessionRow {
    id: Uuid,
    user_id: Uuid,
    role: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/logout",
    responses(
        (status = 204, description = "Current session revoked and cookie cleared")
    )
)]
pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(CookieJar, StatusCode), ApiError> {
    if let Some(raw_token) = jar
        .get(SESSION_COOKIE_NAME)
        .map(Cookie::value)
        .filter(|v| !v.is_empty())
    {
        let token_hash = hash_token(raw_token);
        let mut tx = state.pool.begin().await?;

        let revoked = sqlx::query_as::<_, RevokedSessionRow>(
            r#"
            UPDATE sessions s
            SET revoked_at = now()
            FROM users u
            WHERE s.user_id = u.id
              AND s.token_hash = $1
              AND s.revoked_at IS NULL
            RETURNING s.id, s.user_id, u.role
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some(revoked) = revoked {
            append_audit_event(
                &mut tx,
                AuditEventInput {
                    actor_id: Some(revoked.user_id),
                    actor_role: &revoked.role,
                    via_coordinator_id: None,
                    entity_type: AuditEntityType::Session,
                    entity_id: revoked.id,
                    action: "session_logged_out",
                    from_state: Some("active"),
                    to_state: Some("revoked"),
                    reason: None,
                },
            )
            .await?;
        }

        tx.commit().await?;
    }

    let updated_jar = jar.remove(build_clear_session_cookie(state.cookie_secure));
    Ok((updated_jar, StatusCode::NO_CONTENT))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/me",
    responses(
        (status = 200, description = "Current authenticated user", body = AuthUser),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody)
    )
)]
pub async fn me(session: AuthenticatedSession) -> Json<AuthUser> {
    Json(session.user)
}

#[derive(sqlx::FromRow)]
struct SessionSummaryRow {
    id: Uuid,
    device_label: String,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/sessions",
    responses(
        (status = 200, description = "Active sessions for current user", body = [SessionSummary]),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody)
    )
)]
pub async fn list_sessions(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<Vec<SessionSummary>>, ApiError> {
    let rows = sqlx::query_as::<_, SessionSummaryRow>(
        r#"
        SELECT id, device_label, created_at, expires_at
        FROM sessions
        WHERE user_id = $1
          AND revoked_at IS NULL
          AND expires_at > now()
        ORDER BY created_at DESC
        "#,
    )
    .bind(session.user.id)
    .fetch_all(&state.pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|row| SessionSummary {
            id: row.id,
            device_label: row.device_label,
            created_at: row.created_at,
            expires_at: row.expires_at,
            is_current: row.id == session.session_id,
        })
        .collect();

    Ok(Json(items))
}

#[derive(sqlx::FromRow)]
struct TargetSessionRow {
    id: Uuid,
    user_id: Uuid,
    revoked_at: Option<DateTime<Utc>>,
}

#[utoipa::path(
    delete,
    path = "/api/v1/auth/sessions/{id}",
    params(
        ("id" = Uuid, Path, description = "Session ID to revoke")
    ),
    responses(
        (status = 204, description = "Session revoked"),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Not allowed to revoke this session", body = crate::error::ErrorBody),
        (status = 404, description = "Session not found", body = crate::error::ErrorBody)
    )
)]
pub async fn revoke_session(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(target_session_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let mut tx = state.pool.begin().await?;

    let target = sqlx::query_as::<_, TargetSessionRow>(
        r#"
        SELECT id, user_id, revoked_at
        FROM sessions
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(target_session_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;

    let allowed = can(
        &session.actor(),
        Action::ManageSession,
        &Target {
            owner_user_id: Some(target.user_id),
            site_id: None,
        },
    );
    if !allowed {
        return Err(ApiError::Forbidden);
    }

    if target.revoked_at.is_none() {
        sqlx::query("UPDATE sessions SET revoked_at = now() WHERE id = $1")
            .bind(target.id)
            .execute(&mut *tx)
            .await?;

        append_audit_event(
            &mut tx,
            AuditEventInput {
                actor_id: Some(session.user.id),
                actor_role: session.user.role.as_str(),
                via_coordinator_id: None,
                entity_type: AuditEntityType::Session,
                entity_id: target.id,
                action: "session_revoked",
                from_state: Some("active"),
                to_state: Some("revoked"),
                reason: None,
            },
        )
        .await?;
    }

    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow)]
struct ClaimTokenRow {
    claim_id: Uuid,
    creative_record_id: Uuid,
    expires_at: DateTime<Utc>,
    claimed_at: Option<DateTime<Utc>>,
    record_user_id: Option<Uuid>,
    record_display_name: String,
    account_state: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/claim",
    request_body = ClaimRequest,
    responses(
        (status = 200, description = "Assisted creative record claimed and session started", body = AuthUser),
        (status = 400, description = "Invalid, expired, or already-used claim token", body = crate::error::ErrorBody),
        (status = 409, description = "Email or record already claimed", body = crate::error::ErrorBody)
    )
)]
pub async fn claim_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(req): Json<ClaimRequest>,
) -> Result<(CookieJar, Json<AuthUser>), ApiError> {
    if !state.rate_limiter.check(&client_key(&headers)) {
        return Err(ApiError::RateLimited);
    }
    let raw_claim_token = req.token.trim();
    if raw_claim_token.is_empty() {
        return Err(ApiError::BadRequest(
            "Enter a valid claim token.".to_string(),
        ));
    }

    let email = normalize_email(&req.email)?;
    validate_password(&req.password)?;
    let requested_display_name = match req.display_name.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(validate_display_name(raw)?),
        _ => None,
    };
    let password_hash = hash_password(&req.password)?;
    let token_hash = hash_token(raw_claim_token);

    let mut tx = state.pool.begin().await?;

    let claim = sqlx::query_as::<_, ClaimTokenRow>(
        r#"
        SELECT ct.id AS claim_id,
               ct.creative_record_id,
               ct.expires_at,
               ct.claimed_at,
               cr.user_id AS record_user_id,
               cr.display_name AS record_display_name,
               cr.account_state
        FROM claim_tokens ct
        INNER JOIN creative_records cr ON cr.id = ct.creative_record_id
        WHERE ct.token_hash = $1
        FOR UPDATE OF ct, cr
        "#,
    )
    .bind(token_hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::BadRequest("Invalid or expired claim token.".to_string()))?;

    if claim.claimed_at.is_some() || claim.expires_at <= Utc::now() {
        return Err(ApiError::BadRequest(
            "This claim token has expired or was already used.".to_string(),
        ));
    }

    if claim.record_user_id.is_some() {
        return Err(ApiError::Conflict(
            "This creative record is already linked to an account.".to_string(),
        ));
    }

    let display_name = requested_display_name.unwrap_or(claim.record_display_name);

    let user_row = sqlx::query_as::<_, UserRow>(
        r#"
        INSERT INTO users (email, password_hash, display_name, role)
        VALUES ($1, $2, $3, 'creative')
        RETURNING id, email, password_hash, display_name, role, site_id
        "#,
    )
    .bind(&email)
    .bind(&password_hash)
    .bind(&display_name)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            ApiError::Conflict("An account with this email already exists.".to_string())
        } else {
            ApiError::Database(err)
        }
    })?;

    let auth_user = user_row.into_auth_user()?;

    sqlx::query(
        r#"
        UPDATE creative_records
        SET user_id = $1,
            account_state = 'active',
            updated_at = now()
        WHERE id = $2
        "#,
    )
    .bind(auth_user.id)
    .bind(claim.creative_record_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("UPDATE claim_tokens SET claimed_at = now() WHERE id = $1")
        .bind(claim.claim_id)
        .execute(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(auth_user.id),
            actor_role: auth_user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: claim.creative_record_id,
            action: "account_claimed",
            from_state: Some(&claim.account_state),
            to_state: Some("active"),
            reason: None,
        },
    )
    .await?;

    let (_session_id, raw_session_token) = create_session(&mut tx, auth_user.id, "browser").await?;

    tx.commit().await?;

    let updated_jar = jar.add(build_session_cookie(raw_session_token, state.cookie_secure));
    Ok((updated_jar, Json(auth_user)))
}

#[derive(sqlx::FromRow)]
struct StaffInviteRow {
    id: Uuid,
    email: String,
    display_name: String,
    role: String,
    site_id: Option<Uuid>,
    expires_at: DateTime<Utc>,
    accepted_at: Option<DateTime<Utc>>,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/accept-staff-invite",
    request_body = AcceptStaffInviteRequest,
    responses(
        (status = 201, description = "Staff account created and session started", body = AuthUser),
        (status = 400, description = "Invalid, expired, or already-used invite token", body = crate::error::ErrorBody),
        (status = 409, description = "Email already registered", body = crate::error::ErrorBody),
        (status = 429, description = "Rate limit exceeded", body = crate::error::ErrorBody)
    )
)]
pub async fn accept_staff_invite(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(req): Json<AcceptStaffInviteRequest>,
) -> Result<(StatusCode, CookieJar, Json<AuthUser>), ApiError> {
    if !state.rate_limiter.check(&client_key(&headers)) {
        return Err(ApiError::RateLimited);
    }

    let raw_token = req.token.trim();
    if raw_token.is_empty() {
        return Err(ApiError::BadRequest(
            "Enter a valid staff invitation token.".to_string(),
        ));
    }
    validate_password(&req.password)?;
    let password_hash = hash_password(&req.password)?;
    let token_hash = hash_token(raw_token);

    let mut tx = state.pool.begin().await?;
    let invite = sqlx::query_as::<_, StaffInviteRow>(
        r#"
        SELECT id, email, display_name, role, site_id, expires_at, accepted_at
        FROM staff_invitations
        WHERE token_hash = $1
        FOR UPDATE
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::BadRequest("Invalid or expired invitation token.".to_string()))?;

    if invite.accepted_at.is_some() || invite.expires_at <= Utc::now() {
        return Err(ApiError::BadRequest(
            "This staff invitation has expired or was already used.".to_string(),
        ));
    }

    let user_row = sqlx::query_as::<_, UserRow>(
        r#"
        INSERT INTO users (email, password_hash, display_name, role, site_id)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, email, password_hash, display_name, role, site_id
        "#,
    )
    .bind(&invite.email)
    .bind(&password_hash)
    .bind(&invite.display_name)
    .bind(&invite.role)
    .bind(invite.site_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            ApiError::Conflict("An account with this email already exists.".to_string())
        } else {
            ApiError::Database(err)
        }
    })?;

    let auth_user = user_row.into_auth_user()?;

    sqlx::query("UPDATE staff_invitations SET accepted_at = now() WHERE id = $1")
        .bind(invite.id)
        .execute(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(auth_user.id),
            actor_role: auth_user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: auth_user.id,
            action: "staff_invite_accepted",
            from_state: Some("invited"),
            to_state: Some("active"),
            reason: None,
        },
    )
    .await?;

    let (_session_id, raw_session_token) = create_session(&mut tx, auth_user.id, "browser").await?;

    tx.commit().await?;

    let updated_jar = jar.add(build_session_cookie(raw_session_token, state.cookie_secure));
    Ok((StatusCode::CREATED, updated_jar, Json(auth_user)))
}

#[derive(sqlx::FromRow)]
struct ResetUserRow {
    id: Uuid,
    email: String,
    role: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/password-reset/request",
    request_body = PasswordResetRequestPayload,
    responses(
        (status = 200, description = "Generic reset response (prevents email enumeration)", body = MessageResponse),
        (status = 429, description = "Rate limit exceeded", body = crate::error::ErrorBody)
    )
)]
pub async fn request_password_reset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PasswordResetRequestPayload>,
) -> Result<Json<MessageResponse>, ApiError> {
    if !state.rate_limiter.check(&client_key(&headers)) {
        return Err(ApiError::RateLimited);
    }

    let generic = MessageResponse {
        message: "If an account matches that email, a password reset notice has been queued."
            .to_string(),
    };

    let Ok(email) = normalize_email(&req.email) else {
        return Ok(Json(generic));
    };

    let user = sqlx::query_as::<_, ResetUserRow>(
        r#"
        SELECT id, email, role
        FROM users
        WHERE lower(email) = $1
          AND is_active = true
        "#,
    )
    .bind(&email)
    .fetch_optional(&state.pool)
    .await?;

    let Some(user) = user else {
        return Ok(Json(generic));
    };

    let raw_token = generate_token();
    let token_hash = hash_token(&raw_token);
    let expires_at = Utc::now() + Duration::hours(PASSWORD_RESET_TTL_HOURS);

    let mut tx = state.pool.begin().await?;
    sqlx::query(
        r#"
        INSERT INTO password_reset_tokens (user_id, token_hash, expires_at)
        VALUES ($1, $2, $3)
        "#,
    )
    .bind(user.id)
    .bind(&token_hash)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;

    let _ = enqueue_job(
        &mut tx,
        JOB_SEND_EMAIL,
        json!({
            "to": user.email,
            "subject": "JUNTO: Password reset",
            "text": format!("Use this one-time password reset token within 1 hour: {raw_token}")
        }),
        None,
    )
    .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(user.id),
            actor_role: &user.role,
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: user.id,
            action: "password_reset_requested",
            from_state: None,
            to_state: None,
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(Json(generic))
}

#[derive(sqlx::FromRow)]
struct ResetTokenRow {
    id: Uuid,
    user_id: Uuid,
    expires_at: DateTime<Utc>,
    used_at: Option<DateTime<Utc>>,
    role: String,
    is_active: bool,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/password-reset/confirm",
    request_body = PasswordResetConfirmPayload,
    responses(
        (status = 200, description = "Password updated and existing sessions revoked", body = MessageResponse),
        (status = 400, description = "Invalid, expired, or already-used reset token", body = crate::error::ErrorBody),
        (status = 429, description = "Rate limit exceeded", body = crate::error::ErrorBody)
    )
)]
pub async fn confirm_password_reset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PasswordResetConfirmPayload>,
) -> Result<Json<MessageResponse>, ApiError> {
    if !state.rate_limiter.check(&client_key(&headers)) {
        return Err(ApiError::RateLimited);
    }

    let raw_token = req.token.trim();
    if raw_token.is_empty() {
        return Err(ApiError::BadRequest(
            "Enter a valid password reset token.".to_string(),
        ));
    }
    validate_password(&req.new_password)?;
    let new_hash = hash_password(&req.new_password)?;
    let token_hash = hash_token(raw_token);

    let mut tx = state.pool.begin().await?;
    let reset = sqlx::query_as::<_, ResetTokenRow>(
        r#"
        SELECT prt.id,
               prt.user_id,
               prt.expires_at,
               prt.used_at,
               u.role,
               u.is_active
        FROM password_reset_tokens prt
        INNER JOIN users u ON u.id = prt.user_id
        WHERE prt.token_hash = $1
        FOR UPDATE OF prt, u
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::BadRequest("Invalid or expired password reset token.".to_string()))?;

    if !reset.is_active || reset.used_at.is_some() || reset.expires_at <= Utc::now() {
        return Err(ApiError::BadRequest(
            "This password reset token has expired or was already used.".to_string(),
        ));
    }

    sqlx::query(
        r#"
        UPDATE users
        SET password_hash = $1,
            updated_at = now()
        WHERE id = $2
        "#,
    )
    .bind(&new_hash)
    .bind(reset.user_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("UPDATE password_reset_tokens SET used_at = now() WHERE id = $1")
        .bind(reset.id)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        r#"
        UPDATE sessions
        SET revoked_at = now()
        WHERE user_id = $1
          AND revoked_at IS NULL
        "#,
    )
    .bind(reset.user_id)
    .execute(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(reset.user_id),
            actor_role: &reset.role,
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: reset.user_id,
            action: "password_reset_completed",
            from_state: None,
            to_state: Some("active"),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(Json(MessageResponse {
        message: "Password updated. Sign in with your new password.".to_string(),
    }))
}
