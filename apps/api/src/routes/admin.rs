use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::{
    generate_token, hash_token, is_unique_violation, normalize_email, validate_display_name,
    AuthenticatedSession,
};
use crate::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use crate::domain::policy::Role;
use crate::error::ApiError;
use crate::jobs::{enqueue_job, JOB_SEND_EMAIL};
use crate::routes::AppState;

const STAFF_INVITE_TTL_DAYS: i64 = 7;
pub const DEFAULT_COUNCIL_INQUIRY_ROUTE: &str =
    "Council-mediated inquiry (pending official ZCCC contact route)";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/council/sites", get(list_sites).post(create_site))
        .route("/api/v1/council/sites/{id}", patch(update_site))
        .route("/api/v1/council/staff", get(list_staff))
        .route("/api/v1/council/staff/invite", post(invite_staff))
        .route("/api/v1/council/staff/{id}", patch(update_staff))
        .route(
            "/api/v1/council/staff/{id}/revoke-sessions",
            post(revoke_staff_sessions),
        )
        .route(
            "/api/v1/council/settings",
            get(get_service_settings).patch(update_service_settings),
        )
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SiteDto {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StaffMemberDto {
    pub id: Uuid,
    pub email: Option<String>,
    pub display_name: String,
    pub role: String,
    pub site_id: Option<Uuid>,
    pub site_name: Option<String>,
    pub is_active: bool,
    pub active_session_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PendingStaffInviteDto {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub role: String,
    pub site_id: Option<Uuid>,
    pub site_name: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StaffListResponse {
    pub staff: Vec<StaffMemberDto>,
    pub pending_invites: Vec<PendingStaffInviteDto>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StaffInviteResponse {
    pub id: Uuid,
    pub token: String,
    pub email: String,
    pub display_name: String,
    pub role: String,
    pub site_id: Option<Uuid>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RevokeSessionsResponse {
    pub revoked_count: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateSitePayload {
    pub code: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSitePayload {
    pub name: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InviteStaffPayload {
    pub email: String,
    pub display_name: String,
    pub role: String,
    pub site_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStaffPayload {
    pub is_active: Option<bool>,
    pub site_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct SiteRow {
    id: Uuid,
    code: String,
    name: String,
    kind: String,
    is_active: bool,
    created_at: DateTime<Utc>,
}

impl SiteRow {
    fn into_dto(self) -> SiteDto {
        SiteDto {
            id: self.id,
            code: self.code,
            name: self.name,
            kind: self.kind,
            is_active: self.is_active,
            created_at: self.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct StaffMemberRow {
    id: Uuid,
    email: Option<String>,
    display_name: String,
    role: String,
    site_id: Option<Uuid>,
    site_name: Option<String>,
    is_active: bool,
    active_session_count: i64,
    created_at: DateTime<Utc>,
}

impl StaffMemberRow {
    fn into_dto(self) -> StaffMemberDto {
        StaffMemberDto {
            id: self.id,
            email: self.email,
            display_name: self.display_name,
            role: self.role,
            site_id: self.site_id,
            site_name: self.site_name,
            is_active: self.is_active,
            active_session_count: self.active_session_count,
            created_at: self.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct PendingInviteRow {
    id: Uuid,
    email: String,
    display_name: String,
    role: String,
    site_id: Option<Uuid>,
    site_name: Option<String>,
    expires_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
}

impl PendingInviteRow {
    fn into_dto(self) -> PendingStaffInviteDto {
        PendingStaffInviteDto {
            id: self.id,
            email: self.email,
            display_name: self.display_name,
            role: self.role,
            site_id: self.site_id,
            site_name: self.site_name,
            expires_at: self.expires_at,
            created_at: self.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct TargetStaffRow {
    role: String,
    site_id: Option<Uuid>,
    is_active: bool,
}

fn require_council(session: &AuthenticatedSession) -> Result<(), ApiError> {
    if session.user.role != Role::Council {
        return Err(ApiError::Forbidden);
    }
    Ok(())
}

async fn ensure_active_site(
    tx: &mut Transaction<'_, Postgres>,
    site_id: Uuid,
) -> Result<(), ApiError> {
    let active: Option<bool> = sqlx::query_scalar("SELECT is_active FROM sites WHERE id = $1")
        .bind(site_id)
        .fetch_optional(&mut **tx)
        .await?;
    match active {
        Some(true) => Ok(()),
        Some(false) => Err(ApiError::BadRequest(
            "Choose an active community hub site.".to_string(),
        )),
        None => Err(ApiError::BadRequest(
            "Selected community hub site was not found.".to_string(),
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/council/sites",
    responses(
        (status = 200, description = "All community hub sites", body = [SiteDto]),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn list_sites(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<Vec<SiteDto>>, ApiError> {
    require_council(&session)?;

    let rows = sqlx::query_as::<_, SiteRow>(
        r#"
        SELECT id, code, name, kind, is_active, created_at
        FROM sites
        ORDER BY name ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(rows.into_iter().map(SiteRow::into_dto).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/sites",
    request_body = CreateSitePayload,
    responses(
        (status = 201, description = "Community hub site created", body = SiteDto),
        (status = 400, description = "Invalid site payload", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 409, description = "Duplicate site code", body = crate::error::ErrorBody)
    )
)]
pub async fn create_site(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<CreateSitePayload>,
) -> Result<(StatusCode, Json<SiteDto>), ApiError> {
    require_council(&session)?;

    let code = req.code.trim().to_ascii_uppercase();
    if code.is_empty() || code.chars().count() > 40 {
        return Err(ApiError::BadRequest(
            "Site code is required (max 40 characters).".to_string(),
        ));
    }
    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > 160 {
        return Err(ApiError::BadRequest(
            "Site name is required (max 160 characters).".to_string(),
        ));
    }
    let kind = req.kind.trim();
    if !matches!(kind, "barangay_hall" | "school" | "council_office") {
        return Err(ApiError::BadRequest(
            "Site kind must be barangay_hall, school, or council_office.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let row = sqlx::query_as::<_, SiteRow>(
        r#"
        INSERT INTO sites (code, name, kind)
        VALUES ($1, $2, $3)
        RETURNING id, code, name, kind, is_active, created_at
        "#,
    )
    .bind(&code)
    .bind(name)
    .bind(kind)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            ApiError::Conflict("A site with this code already exists.".to_string())
        } else {
            ApiError::Database(err)
        }
    })?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: row.id,
            action: "site_created",
            from_state: None,
            to_state: Some("active"),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row.into_dto())))
}

#[utoipa::path(
    patch,
    path = "/api/v1/council/sites/{id}",
    params(
        ("id" = Uuid, Path, description = "Site ID")
    ),
    request_body = UpdateSitePayload,
    responses(
        (status = 200, description = "Site updated", body = SiteDto),
        (status = 400, description = "Invalid site name", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Site not found", body = crate::error::ErrorBody)
    )
)]
pub async fn update_site(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateSitePayload>,
) -> Result<Json<SiteDto>, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let current = sqlx::query_as::<_, SiteRow>(
        "SELECT id, code, name, kind, is_active, created_at FROM sites WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;

    let new_name = match req.name.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 160 {
                return Err(ApiError::BadRequest(
                    "Site name must be between 1 and 160 characters.".to_string(),
                ));
            }
            trimmed.to_string()
        }
        None => current.name.clone(),
    };
    let new_active = req.is_active.unwrap_or(current.is_active);

    let updated = sqlx::query_as::<_, SiteRow>(
        r#"
        UPDATE sites
        SET name = $1,
            is_active = $2
        WHERE id = $3
        RETURNING id, code, name, kind, is_active, created_at
        "#,
    )
    .bind(&new_name)
    .bind(new_active)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    let from_state = if current.is_active {
        "active"
    } else {
        "inactive"
    };
    let to_state = if new_active { "active" } else { "inactive" };

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: id,
            action: "site_updated",
            from_state: Some(from_state),
            to_state: Some(to_state),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(Json(updated.into_dto()))
}

#[utoipa::path(
    get,
    path = "/api/v1/council/staff",
    responses(
        (status = 200, description = "Staff roster with active session counts and pending invitations", body = StaffListResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn list_staff(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<StaffListResponse>, ApiError> {
    require_council(&session)?;

    let staff_rows = sqlx::query_as::<_, StaffMemberRow>(
        r#"
        SELECT u.id,
               u.email,
               u.display_name,
               u.role,
               u.site_id,
               s.name AS site_name,
               u.is_active,
               (
                   SELECT count(*)::bigint
                   FROM sessions sess
                   WHERE sess.user_id = u.id
                     AND sess.revoked_at IS NULL
                     AND sess.expires_at > now()
               ) AS active_session_count,
               u.created_at
        FROM users u
        LEFT JOIN sites s ON s.id = u.site_id
        WHERE u.role IN ('coordinator', 'council')
        ORDER BY u.created_at ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let invite_rows = sqlx::query_as::<_, PendingInviteRow>(
        r#"
        SELECT si.id,
               si.email,
               si.display_name,
               si.role,
               si.site_id,
               s.name AS site_name,
               si.expires_at,
               si.created_at
        FROM staff_invitations si
        LEFT JOIN sites s ON s.id = si.site_id
        WHERE si.accepted_at IS NULL
          AND si.expires_at > now()
        ORDER BY si.created_at DESC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(StaffListResponse {
        staff: staff_rows
            .into_iter()
            .map(StaffMemberRow::into_dto)
            .collect(),
        pending_invites: invite_rows
            .into_iter()
            .map(PendingInviteRow::into_dto)
            .collect(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/staff/invite",
    request_body = InviteStaffPayload,
    responses(
        (status = 201, description = "Staff invitation created and email queued", body = StaffInviteResponse),
        (status = 400, description = "Invalid invite details", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 409, description = "Email already belongs to a user account", body = crate::error::ErrorBody)
    )
)]
pub async fn invite_staff(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<InviteStaffPayload>,
) -> Result<(StatusCode, Json<StaffInviteResponse>), ApiError> {
    require_council(&session)?;

    let email = normalize_email(&req.email)?;
    let display_name = validate_display_name(&req.display_name)?;
    let role = req.role.trim();
    if !matches!(role, "coordinator" | "council") {
        return Err(ApiError::BadRequest(
            "Staff role must be coordinator or council.".to_string(),
        ));
    }
    if role == "coordinator" && req.site_id.is_none() {
        return Err(ApiError::BadRequest(
            "Assign an active site when inviting a coordinator.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;

    if let Some(site_id) = req.site_id {
        ensure_active_site(&mut tx, site_id).await?;
    }

    let email_exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE lower(email) = $1)")
            .bind(&email)
            .fetch_one(&mut *tx)
            .await?;
    if email_exists {
        return Err(ApiError::Conflict(
            "An account with this email already exists.".to_string(),
        ));
    }

    let raw_token = generate_token();
    let token_hash = hash_token(&raw_token);
    let expires_at = Utc::now() + Duration::days(STAFF_INVITE_TTL_DAYS);
    let site_id = if role == "coordinator" {
        req.site_id
    } else {
        None
    };

    let invite_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO staff_invitations (
            email, display_name, role, site_id, token_hash, invited_by_user_id, expires_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id
        "#,
    )
    .bind(&email)
    .bind(&display_name)
    .bind(role)
    .bind(site_id)
    .bind(&token_hash)
    .bind(session.user.id)
    .bind(expires_at)
    .fetch_one(&mut *tx)
    .await?;

    let _ = enqueue_job(
        &mut tx,
        JOB_SEND_EMAIL,
        json!({
            "to": email,
            "subject": "JUNTO: Staff invitation",
            "text": "You have been invited to join JUNTO staff. Open /access and choose Staff invite to set your password."
        }),
        None,
    )
    .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: invite_id,
            action: "staff_invited",
            from_state: None,
            to_state: Some("invited"),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(StaffInviteResponse {
            id: invite_id,
            token: raw_token,
            email,
            display_name,
            role: role.to_string(),
            site_id,
            expires_at,
        }),
    ))
}

#[utoipa::path(
    patch,
    path = "/api/v1/council/staff/{id}",
    params(
        ("id" = Uuid, Path, description = "Staff user ID")
    ),
    request_body = UpdateStaffPayload,
    responses(
        (status = 200, description = "Staff member updated", body = StaffMemberDto),
        (status = 400, description = "Invalid site or role constraint", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Staff member not found", body = crate::error::ErrorBody),
        (status = 409, description = "Cannot deactivate your own account", body = crate::error::ErrorBody)
    )
)]
pub async fn update_staff(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateStaffPayload>,
) -> Result<Json<StaffMemberDto>, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let target = sqlx::query_as::<_, TargetStaffRow>(
        r#"
        SELECT role, site_id, is_active
        FROM users
        WHERE id = $1
          AND role IN ('coordinator', 'council')
        FOR UPDATE
        "#,
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;

    if req.is_active == Some(false) && id == session.user.id {
        return Err(ApiError::Conflict(
            "You cannot deactivate your own council account.".to_string(),
        ));
    }

    let new_active = req.is_active.unwrap_or(target.is_active);
    let new_site_id = match target.role.as_str() {
        "coordinator" => {
            let sid = req.site_id.or(target.site_id).ok_or_else(|| {
                ApiError::BadRequest("Coordinators must remain assigned to a site.".to_string())
            })?;
            ensure_active_site(&mut tx, sid).await?;
            Some(sid)
        }
        _ => None,
    };

    sqlx::query(
        r#"
        UPDATE users
        SET is_active = $1,
            site_id = $2,
            updated_at = now()
        WHERE id = $3
        "#,
    )
    .bind(new_active)
    .bind(new_site_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    if !new_active {
        sqlx::query(
            r#"
            UPDATE sessions
            SET revoked_at = now()
            WHERE user_id = $1
              AND revoked_at IS NULL
            "#,
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }

    let from_state = if target.is_active {
        "active"
    } else {
        "inactive"
    };
    let to_state = if new_active { "active" } else { "inactive" };

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: id,
            action: "staff_updated",
            from_state: Some(from_state),
            to_state: Some(to_state),
            reason: None,
        },
    )
    .await?;

    let row = sqlx::query_as::<_, StaffMemberRow>(
        r#"
        SELECT u.id,
               u.email,
               u.display_name,
               u.role,
               u.site_id,
               s.name AS site_name,
               u.is_active,
               (
                   SELECT count(*)::bigint
                   FROM sessions sess
                   WHERE sess.user_id = u.id
                     AND sess.revoked_at IS NULL
                     AND sess.expires_at > now()
               ) AS active_session_count,
               u.created_at
        FROM users u
        LEFT JOIN sites s ON s.id = u.site_id
        WHERE u.id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(row.into_dto()))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/staff/{id}/revoke-sessions",
    params(
        ("id" = Uuid, Path, description = "Staff user ID")
    ),
    responses(
        (status = 200, description = "All active sessions revoked for staff member", body = RevokeSessionsResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Staff member not found", body = crate::error::ErrorBody)
    )
)]
pub async fn revoke_staff_sessions(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
) -> Result<Json<RevokeSessionsResponse>, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id = $1 AND role IN ('coordinator', 'council'))",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if !exists {
        return Err(ApiError::NotFound);
    }

    let result = sqlx::query(
        r#"
        UPDATE sessions
        SET revoked_at = now()
        WHERE user_id = $1
          AND revoked_at IS NULL
        "#,
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;

    let revoked_count = i64::try_from(result.rows_affected()).unwrap_or(0);

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Session,
            entity_id: id,
            action: "sessions_revoked_by_council",
            from_state: Some("active"),
            to_state: Some("revoked"),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(Json(RevokeSessionsResponse { revoked_count }))
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServiceSettingsDto {
    pub council_inquiry_route: String,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateServiceSettingsPayload {
    pub council_inquiry_route: String,
}

#[derive(sqlx::FromRow)]
struct ServiceSettingRow {
    value: String,
    updated_at: DateTime<Utc>,
}

fn fallback_council_inquiry_route() -> String {
    std::env::var("COUNCIL_INQUIRY_ROUTE")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_COUNCIL_INQUIRY_ROUTE.to_string())
}

pub async fn resolve_council_inquiry_route(pool: &sqlx::PgPool) -> Result<String, ApiError> {
    let row = sqlx::query_scalar::<_, String>(
        "SELECT value FROM service_settings WHERE key = 'council_inquiry_route'",
    )
    .fetch_optional(pool)
    .await?;

    Ok(row
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(fallback_council_inquiry_route))
}

#[utoipa::path(
    get,
    path = "/api/v1/council/settings",
    responses(
        (status = 200, description = "Current council service settings", body = ServiceSettingsDto),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn get_service_settings(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<ServiceSettingsDto>, ApiError> {
    require_council(&session)?;

    let row = sqlx::query_as::<_, ServiceSettingRow>(
        "SELECT value, updated_at FROM service_settings WHERE key = 'council_inquiry_route'",
    )
    .fetch_optional(&state.pool)
    .await?;

    let dto = match row {
        Some(r) => ServiceSettingsDto {
            council_inquiry_route: r.value,
            updated_at: Some(r.updated_at),
        },
        None => ServiceSettingsDto {
            council_inquiry_route: fallback_council_inquiry_route(),
            updated_at: None,
        },
    };

    Ok(Json(dto))
}

#[utoipa::path(
    patch,
    path = "/api/v1/council/settings",
    request_body = UpdateServiceSettingsPayload,
    responses(
        (status = 200, description = "Updated council service settings", body = ServiceSettingsDto),
        (status = 400, description = "Invalid inquiry route", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn update_service_settings(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(payload): Json<UpdateServiceSettingsPayload>,
) -> Result<Json<ServiceSettingsDto>, ApiError> {
    require_council(&session)?;

    let trimmed = payload.council_inquiry_route.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 300 {
        return Err(ApiError::BadRequest(
            "Council inquiry route must be between 1 and 300 characters.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let previous = sqlx::query_scalar::<_, String>(
        "SELECT value FROM service_settings WHERE key = 'council_inquiry_route'",
    )
    .fetch_optional(&mut *tx)
    .await?;

    let row = sqlx::query_as::<_, ServiceSettingRow>(
        r#"
        INSERT INTO service_settings (key, value, updated_by_user_id, updated_at)
        VALUES ('council_inquiry_route', $1, $2, now())
        ON CONFLICT (key) DO UPDATE
        SET value = EXCLUDED.value,
            updated_by_user_id = EXCLUDED.updated_by_user_id,
            updated_at = now()
        RETURNING value, updated_at
        "#,
    )
    .bind(trimmed)
    .bind(session.user.id)
    .fetch_one(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: session.user.id,
            action: "service_settings_updated",
            from_state: previous.as_deref(),
            to_state: Some(trimmed),
            reason: Some("council_inquiry_route"),
        },
    )
    .await?;

    tx.commit().await?;

    Ok(Json(ServiceSettingsDto {
        council_inquiry_route: row.value,
        updated_at: Some(row.updated_at),
    }))
}
