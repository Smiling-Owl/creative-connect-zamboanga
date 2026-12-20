use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::{generate_token, hash_token, AuthenticatedSession};
use crate::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use crate::domain::policy::{can, Action, Role, Target};
use crate::domain::records::{
    public_content_fingerprint, validate_intake, EvidenceItem, IntakeInput,
};
use crate::error::ApiError;
use crate::routes::records::{
    AuditEventDto, AuditEventRow, CaseDto, CaseRow, CreativeRecordDetail, RecordRow, RECORD_COLUMNS,
};
use crate::routes::AppState;

const CLAIM_TOKEN_TTL_DAYS: i64 = 7;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/coordinator/records", get(list_site_records))
        .route("/api/v1/coordinator/records/{id}", get(get_site_record))
        .route(
            "/api/v1/coordinator/records/{id}/notes",
            post(add_followup_note),
        )
        .route(
            "/api/v1/coordinator/records/{id}/profile",
            patch(update_site_profile),
        )
        .route(
            "/api/v1/coordinator/records/{id}/claim-token",
            post(issue_claim_token),
        )
}

#[derive(Debug, Deserialize)]
pub struct CoordinatorRecordsQuery {
    pub q: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CoordinatorRecordResponse {
    pub record: CreativeRecordDetail,
    pub history: Vec<AuditEventDto>,
    pub cases: Vec<CaseDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CoordinatorNotePayload {
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CoordinatorProfileUpdatePayload {
    pub base_version: Option<i32>,
    pub display_name: String,
    pub legal_name: String,
    pub domain: String,
    pub subsector: String,
    pub practice: String,
    pub skills: Vec<String>,
    pub general_location: String,
    #[serde(default)]
    pub interests: Vec<String>,
    pub followup_mode: String,
    pub followup_channel: Option<String>,
    pub evidence_items: Vec<EvidenceItem>,
    pub acknowledged_info_use: bool,
    pub creative_consented: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClaimTokenResponse {
    pub token: String,
    pub expires_at: DateTime<Utc>,
    pub record_id: Uuid,
    pub council_reference: Option<String>,
}

fn require_coordinator_site(session: &AuthenticatedSession) -> Result<Uuid, ApiError> {
    if session.user.role != Role::Coordinator {
        return Err(ApiError::Forbidden);
    }
    session.user.site_id.ok_or(ApiError::Forbidden)
}

fn clean_opt(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

#[utoipa::path(
    get,
    path = "/api/v1/coordinator/records",
    responses(
        (status = 200, description = "Creative records assigned to the coordinator's site", body = [CreativeRecordDetail]),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Coordinator role with site assignment required", body = crate::error::ErrorBody)
    )
)]
pub async fn list_site_records(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(filter): Query<CoordinatorRecordsQuery>,
) -> Result<Json<Vec<CreativeRecordDetail>>, ApiError> {
    let site_id = require_coordinator_site(&session)?;

    let sql = format!(
        r#"
        SELECT {RECORD_COLUMNS}
        FROM creative_records
        WHERE intake_site_id = $1
          AND ($2::text IS NULL OR app_state = $2)
          AND (
            $3::text IS NULL
            OR display_name ILIKE '%' || $3 || '%'
            OR council_reference ILIKE '%' || $3 || '%'
            OR practice ILIKE '%' || $3 || '%'
          )
        ORDER BY updated_at DESC
        LIMIT 200
        "#
    );

    let rows = sqlx::query_as::<_, RecordRow>(&sql)
        .bind(site_id)
        .bind(clean_opt(filter.status.as_deref()))
        .bind(clean_opt(filter.q.as_deref()))
        .fetch_all(&state.pool)
        .await?;

    let records = rows.into_iter().map(RecordRow::into_detail).collect();
    Ok(Json(records))
}

#[utoipa::path(
    get,
    path = "/api/v1/coordinator/records/{id}",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    responses(
        (status = 200, description = "Assigned-site creative record with history and cases", body = CoordinatorRecordResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Record outside coordinator's assigned site", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody)
    )
)]
pub async fn get_site_record(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
) -> Result<Json<CoordinatorRecordResponse>, ApiError> {
    let site_id = require_coordinator_site(&session)?;

    let sql = format!("SELECT {RECORD_COLUMNS} FROM creative_records WHERE id = $1");
    let row = sqlx::query_as::<_, RecordRow>(&sql)
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(ApiError::NotFound)?;

    let allowed = row.intake_site_id == Some(site_id)
        && can(
            &session.actor(),
            Action::ViewCreativeRecord,
            &Target {
                owner_user_id: row.user_id,
                site_id: row.intake_site_id,
            },
        );
    if !allowed {
        return Err(ApiError::Forbidden);
    }

    let history_rows = sqlx::query_as::<_, AuditEventRow>(
        r#"
        SELECT id, actor_id, actor_role, via_coordinator_id, entity_type,
               entity_id, action, from_state, to_state, reason, created_at
        FROM audit_events
        WHERE entity_type = 'creative_record'
          AND entity_id = $1
        ORDER BY id DESC
        LIMIT 30
        "#,
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;

    let case_rows = sqlx::query_as::<_, CaseRow>(
        r#"
        SELECT id, creative_record_id, referral_id, kind, state, reason,
               resolution_note, resolved_at, created_at, updated_at
        FROM cases
        WHERE creative_record_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(CoordinatorRecordResponse {
        record: row.into_detail(),
        history: history_rows
            .into_iter()
            .map(AuditEventRow::into_dto)
            .collect(),
        cases: case_rows.into_iter().map(CaseRow::into_dto).collect(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/coordinator/records/{id}/notes",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = CoordinatorNotePayload,
    responses(
        (status = 201, description = "Coordinator follow-up note recorded in audit log", body = AuditEventDto),
        (status = 400, description = "Empty follow-up note", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Record outside coordinator's assigned site", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody)
    )
)]
pub async fn add_followup_note(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<CoordinatorNotePayload>,
) -> Result<(StatusCode, Json<AuditEventDto>), ApiError> {
    let site_id = require_coordinator_site(&session)?;
    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(ApiError::BadRequest(
            "Enter a follow-up note before saving.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, RecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if row.intake_site_id != Some(site_id) {
        return Err(ApiError::Forbidden);
    }

    let event_id = append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: Some(session.user.id),
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action: "coordinator_followup_note",
            from_state: Some(&row.app_state),
            to_state: Some(&row.app_state),
            reason: Some(reason),
        },
    )
    .await?;

    let event_row = sqlx::query_as::<_, AuditEventRow>(
        r#"
        SELECT id, actor_id, actor_role, via_coordinator_id, entity_type,
               entity_id, action, from_state, to_state, reason, created_at
        FROM audit_events
        WHERE id = $1
        "#,
    )
    .bind(event_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(event_row.into_dto())))
}

#[utoipa::path(
    patch,
    path = "/api/v1/coordinator/records/{id}/profile",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = CoordinatorProfileUpdatePayload,
    responses(
        (status = 200, description = "Consented assisted profile updated", body = CreativeRecordDetail),
        (status = 400, description = "Missing creative consent or validation error", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Record outside coordinator's assigned site", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Version conflict with current server snapshot", body = crate::error::ErrorBody)
    )
)]
pub async fn update_site_profile(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<CoordinatorProfileUpdatePayload>,
) -> Result<Json<CreativeRecordDetail>, ApiError> {
    let site_id = require_coordinator_site(&session)?;
    if !req.creative_consented {
        return Err(ApiError::BadRequest(
            "Confirm the creative's explicit consent before updating this profile.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, RecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    let allowed = row.intake_site_id == Some(site_id)
        && can(
            &session.actor(),
            Action::UpdateCreativeRecord,
            &Target {
                owner_user_id: row.user_id,
                site_id: row.intake_site_id,
            },
        );
    if !allowed {
        return Err(ApiError::Forbidden);
    }

    if req.base_version.is_some_and(|v| v != row.version) {
        let snapshot = serde_json::to_value(row.into_detail())
            .map_err(|e| ApiError::Internal(format!("serialize conflict snapshot: {e}")))?;
        return Err(ApiError::VersionConflict(Box::new(snapshot)));
    }

    let validated = validate_intake(&IntakeInput {
        display_name: &req.display_name,
        legal_name: &req.legal_name,
        domain: &req.domain,
        subsector: &req.subsector,
        practice: &req.practice,
        skills: &req.skills,
        general_location: &req.general_location,
        interests: &req.interests,
        followup_mode: &req.followup_mode,
        followup_channel: req.followup_channel.as_deref(),
        evidence_items: &req.evidence_items,
        acknowledged_info_use: req.acknowledged_info_use,
        allow_coordinator_mediated: true,
    })
    .map_err(ApiError::BadRequest)?;

    let followup_coordinator_id = if validated.followup_mode == "coordinator_mediated" {
        Some(session.user.id)
    } else {
        None
    };

    let (new_update_pending, new_public_review_state) = if row.app_state == "verified" {
        let new_fp = public_content_fingerprint(
            &validated.display_name,
            &validated.domain,
            &validated.subsector,
            &validated.practice,
            &validated.skills,
            &validated.general_location,
            &validated.evidence_items,
        );
        let baseline_fp = row.approved_public_fingerprint.clone().unwrap_or_else(|| {
            let prev_skills: Vec<String> =
                serde_json::from_value(row.skills.clone()).unwrap_or_default();
            let prev_evidence: Vec<EvidenceItem> =
                serde_json::from_value(row.evidence_items.clone()).unwrap_or_default();
            public_content_fingerprint(
                &row.display_name,
                &row.domain,
                &row.subsector,
                &row.practice,
                &prev_skills,
                &row.general_location,
                &prev_evidence,
            )
        });
        if new_fp != baseline_fp {
            (true, "pending".to_string())
        } else {
            (row.update_pending, row.public_review_state.clone())
        }
    } else {
        (row.update_pending, row.public_review_state.clone())
    };

    let skills_json = serde_json::to_value(&validated.skills)
        .map_err(|e| ApiError::Internal(format!("serialize skills: {e}")))?;
    let interests_json = serde_json::to_value(&validated.interests)
        .map_err(|e| ApiError::Internal(format!("serialize interests: {e}")))?;
    let evidence_json = serde_json::to_value(&validated.evidence_items)
        .map_err(|e| ApiError::Internal(format!("serialize evidence: {e}")))?;

    let update_sql = format!(
        r#"
        UPDATE creative_records
        SET display_name = $1,
            legal_name = $2,
            domain = $3,
            subsector = $4,
            practice = $5,
            skills = $6,
            general_location = $7,
            interests = $8,
            followup_mode = $9,
            followup_channel = $10,
            followup_coordinator_id = $11,
            evidence_items = $12,
            update_pending = $13,
            public_review_state = $14,
            version = version + 1,
            updated_at = now()
        WHERE id = $15
        RETURNING {RECORD_COLUMNS}
        "#
    );

    let updated = sqlx::query_as::<_, RecordRow>(&update_sql)
        .bind(&validated.display_name)
        .bind(&validated.legal_name)
        .bind(&validated.domain)
        .bind(&validated.subsector)
        .bind(&validated.practice)
        .bind(&skills_json)
        .bind(&validated.general_location)
        .bind(&interests_json)
        .bind(&validated.followup_mode)
        .bind(&validated.followup_channel)
        .bind(followup_coordinator_id)
        .bind(&evidence_json)
        .bind(new_update_pending)
        .bind(&new_public_review_state)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: Some(session.user.id),
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action: "coordinator_profile_updated",
            from_state: Some(&row.app_state),
            to_state: Some(&row.app_state),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;

    Ok(Json(updated.into_detail()))
}

#[utoipa::path(
    post,
    path = "/api/v1/coordinator/records/{id}/claim-token",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    responses(
        (status = 201, description = "Single-use account claim token issued", body = ClaimTokenResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Record outside coordinator's assigned site", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Record already linked to an active account", body = crate::error::ErrorBody)
    )
)]
pub async fn issue_claim_token(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ClaimTokenResponse>), ApiError> {
    let site_id = require_coordinator_site(&session)?;

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, RecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    let allowed = row.intake_site_id == Some(site_id)
        && can(
            &session.actor(),
            Action::IssueClaimToken,
            &Target {
                owner_user_id: row.user_id,
                site_id: row.intake_site_id,
            },
        );
    if !allowed {
        return Err(ApiError::Forbidden);
    }

    if row.user_id.is_some() || row.account_state == "active" {
        return Err(ApiError::Conflict(
            "This creative record is already linked to an active account.".to_string(),
        ));
    }

    let raw_token = generate_token();
    let token_hash = hash_token(&raw_token);
    let expires_at = Utc::now() + Duration::days(CLAIM_TOKEN_TTL_DAYS);

    sqlx::query(
        r#"
        INSERT INTO claim_tokens (
            creative_record_id, token_hash, issued_by_user_id, expires_at
        )
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(id)
    .bind(&token_hash)
    .bind(session.user.id)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE creative_records
        SET account_state = 'invited',
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: Some(session.user.id),
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action: "claim_token_issued",
            from_state: Some(&row.account_state),
            to_state: Some("invited"),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(ClaimTokenResponse {
            token: raw_token,
            expires_at,
            record_id: id,
            council_reference: row.council_reference,
        }),
    ))
}
