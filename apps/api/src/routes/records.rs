use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::{is_unique_violation, AuthenticatedSession};
use crate::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use crate::domain::policy::{can, Action, Role, Target};
use crate::domain::records::{
    is_listed, public_content_fingerprint, validate_intake, EvidenceItem, IntakeInput,
};
use crate::error::ApiError;
use crate::routes::referrals::{ReferralDto, ReferralJoinRow, REFERRAL_SELECT};
use crate::routes::uploads::{UploadDto, UploadRow};
use crate::routes::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/records", post(create_record))
        .route("/api/v1/records/me", get(get_my_record))
        .route("/api/v1/records/me/export", get(export_my_data))
        .route("/api/v1/records/{id}", get(get_record).patch(update_record))
        .route("/api/v1/records/{id}/visibility", patch(set_visibility))
        .route("/api/v1/records/{id}/cases", post(create_case))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IntakePayload {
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
    #[serde(default)]
    pub opted_in: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRecordPayload {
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
    pub opted_in: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VisibilityPayload {
    pub opted_in: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateCasePayload {
    pub kind: String,
    pub reason: String,
}

/// Creative record detail DTO. Intentionally excludes `internal_notes`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreativeRecordDetail {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub council_reference: Option<String>,
    pub display_name: String,
    pub legal_name: String,
    pub domain: String,
    pub subsector: String,
    pub practice: String,
    pub skills: Vec<String>,
    pub general_location: String,
    pub interests: Vec<String>,
    pub followup_mode: String,
    pub followup_channel: Option<String>,
    pub followup_coordinator_id: Option<Uuid>,
    pub evidence_items: Vec<EvidenceItem>,
    pub intake_source: String,
    pub intake_site_id: Option<Uuid>,
    pub intake_coordinator_id: Option<Uuid>,
    pub acknowledged_info_use: bool,
    pub account_state: String,
    pub version: i32,
    pub app_state: String,
    pub received_at: DateTime<Utc>,
    pub latest_receipt_at: DateTime<Utc>,
    pub duplicate_flag: bool,
    pub duplicate_linked_to_id: Option<Uuid>,
    pub update_pending: bool,
    pub update_reason: Option<String>,
    pub opted_in: bool,
    pub public_review_state: String,
    pub is_listed: bool,
    pub anonymized_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportAccountDto {
    pub id: Uuid,
    pub email: Option<String>,
    pub display_name: String,
    pub role: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreativeDataExportDto {
    pub exported_at: DateTime<Utc>,
    pub notice: String,
    pub account: ExportAccountDto,
    pub record: Option<CreativeRecordDetail>,
    pub uploads: Vec<UploadDto>,
    pub referrals: Vec<ReferralDto>,
    pub cases: Vec<CaseDto>,
    pub audit_history: Vec<AuditEventDto>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuditEventDto {
    pub id: i64,
    pub actor_id: Option<Uuid>,
    pub actor_role: String,
    pub via_coordinator_id: Option<Uuid>,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub action: String,
    pub from_state: Option<String>,
    pub to_state: Option<String>,
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CaseDto {
    pub id: Uuid,
    pub creative_record_id: Uuid,
    pub referral_id: Option<Uuid>,
    pub kind: String,
    pub state: String,
    pub reason: String,
    pub resolution_note: Option<String>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreativeHomeResponse {
    pub record: Option<CreativeRecordDetail>,
    pub history: Vec<AuditEventDto>,
    pub cases: Vec<CaseDto>,
}

#[derive(sqlx::FromRow)]
pub(crate) struct RecordRow {
    pub(crate) id: Uuid,
    pub(crate) user_id: Option<Uuid>,
    pub(crate) council_reference: Option<String>,
    pub(crate) display_name: String,
    pub(crate) legal_name: String,
    pub(crate) domain: String,
    pub(crate) subsector: String,
    pub(crate) practice: String,
    pub(crate) skills: Value,
    pub(crate) general_location: String,
    pub(crate) interests: Value,
    pub(crate) followup_mode: String,
    pub(crate) followup_channel: Option<String>,
    pub(crate) followup_coordinator_id: Option<Uuid>,
    pub(crate) evidence_items: Value,
    pub(crate) intake_source: String,
    pub(crate) intake_site_id: Option<Uuid>,
    pub(crate) intake_coordinator_id: Option<Uuid>,
    pub(crate) acknowledged_info_use: bool,
    pub(crate) account_state: String,
    pub(crate) version: i32,
    pub(crate) app_state: String,
    pub(crate) received_at: DateTime<Utc>,
    pub(crate) latest_receipt_at: DateTime<Utc>,
    pub(crate) duplicate_flag: bool,
    pub(crate) duplicate_linked_to_id: Option<Uuid>,
    pub(crate) update_pending: bool,
    pub(crate) update_reason: Option<String>,
    pub(crate) opted_in: bool,
    pub(crate) public_review_state: String,
    pub(crate) approved_public_fingerprint: Option<String>,
    pub(crate) anonymized_at: Option<DateTime<Utc>>,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
}

impl RecordRow {
    pub(crate) fn into_detail(self) -> CreativeRecordDetail {
        let skills: Vec<String> = serde_json::from_value(self.skills).unwrap_or_default();
        let interests: Vec<String> = serde_json::from_value(self.interests).unwrap_or_default();
        let evidence_items: Vec<EvidenceItem> =
            serde_json::from_value(self.evidence_items).unwrap_or_default();
        let listed = is_listed(
            &self.app_state,
            self.opted_in,
            &self.public_review_state,
            self.duplicate_linked_to_id,
        );

        CreativeRecordDetail {
            id: self.id,
            user_id: self.user_id,
            council_reference: self.council_reference,
            display_name: self.display_name,
            legal_name: self.legal_name,
            domain: self.domain,
            subsector: self.subsector,
            practice: self.practice,
            skills,
            general_location: self.general_location,
            interests,
            followup_mode: self.followup_mode,
            followup_channel: self.followup_channel,
            followup_coordinator_id: self.followup_coordinator_id,
            evidence_items,
            intake_source: self.intake_source,
            intake_site_id: self.intake_site_id,
            intake_coordinator_id: self.intake_coordinator_id,
            acknowledged_info_use: self.acknowledged_info_use,
            account_state: self.account_state,
            version: self.version,
            app_state: self.app_state,
            received_at: self.received_at,
            latest_receipt_at: self.latest_receipt_at,
            duplicate_flag: self.duplicate_flag,
            duplicate_linked_to_id: self.duplicate_linked_to_id,
            update_pending: self.update_pending,
            update_reason: self.update_reason,
            opted_in: self.opted_in,
            public_review_state: self.public_review_state,
            is_listed: listed,
            anonymized_at: self.anonymized_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[derive(sqlx::FromRow)]
pub(crate) struct AuditEventRow {
    pub(crate) id: i64,
    pub(crate) actor_id: Option<Uuid>,
    pub(crate) actor_role: String,
    pub(crate) via_coordinator_id: Option<Uuid>,
    pub(crate) entity_type: String,
    pub(crate) entity_id: Uuid,
    pub(crate) action: String,
    pub(crate) from_state: Option<String>,
    pub(crate) to_state: Option<String>,
    pub(crate) reason: Option<String>,
    pub(crate) created_at: DateTime<Utc>,
}

impl AuditEventRow {
    pub(crate) fn into_dto(self) -> AuditEventDto {
        AuditEventDto {
            id: self.id,
            actor_id: self.actor_id,
            actor_role: self.actor_role,
            via_coordinator_id: self.via_coordinator_id,
            entity_type: self.entity_type,
            entity_id: self.entity_id,
            action: self.action,
            from_state: self.from_state,
            to_state: self.to_state,
            reason: self.reason,
            created_at: self.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
pub(crate) struct CaseRow {
    pub(crate) id: Uuid,
    pub(crate) creative_record_id: Uuid,
    pub(crate) referral_id: Option<Uuid>,
    pub(crate) kind: String,
    pub(crate) state: String,
    pub(crate) reason: String,
    pub(crate) resolution_note: Option<String>,
    pub(crate) resolved_at: Option<DateTime<Utc>>,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
}

impl CaseRow {
    pub(crate) fn into_dto(self) -> CaseDto {
        CaseDto {
            id: self.id,
            creative_record_id: self.creative_record_id,
            referral_id: self.referral_id,
            kind: self.kind,
            state: self.state,
            reason: self.reason,
            resolution_note: self.resolution_note,
            resolved_at: self.resolved_at,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

pub(crate) const RECORD_COLUMNS: &str = r#"
    id, user_id, council_reference, display_name, legal_name,
    domain, subsector, practice, skills, general_location, interests,
    followup_mode, followup_channel, followup_coordinator_id, evidence_items,
    intake_source, intake_site_id, intake_coordinator_id,
    acknowledged_info_use, account_state, version, app_state,
    received_at, latest_receipt_at, duplicate_flag, duplicate_linked_to_id,
    update_pending, update_reason, opted_in, public_review_state,
    approved_public_fingerprint, anonymized_at, created_at, updated_at
"#;

#[derive(sqlx::FromRow)]
struct IdempotencyRow {
    response_status: i32,
    response_body: Value,
}

fn extract_idempotency_key(headers: &HeaderMap) -> Option<String> {
    headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .map(ToString::to_string)
}

async fn find_idempotency_replay(
    tx: &mut Transaction<'_, Postgres>,
    actor_id: Uuid,
    key: &str,
    endpoint: &str,
) -> Result<Option<(StatusCode, CreativeRecordDetail)>, ApiError> {
    let row = sqlx::query_as::<_, IdempotencyRow>(
        r#"
        SELECT response_status, response_body
        FROM idempotency_keys
        WHERE actor_id = $1
          AND idempotency_key = $2
          AND endpoint = $3
        "#,
    )
    .bind(actor_id)
    .bind(key)
    .bind(endpoint)
    .fetch_optional(&mut **tx)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };
    let status = u16::try_from(row.response_status)
        .ok()
        .and_then(|code| StatusCode::from_u16(code).ok())
        .unwrap_or(StatusCode::OK);
    let detail: CreativeRecordDetail = serde_json::from_value(row.response_body)
        .map_err(|e| ApiError::Internal(format!("deserialize idempotency replay: {e}")))?;
    Ok(Some((status, detail)))
}

async fn store_idempotency_response(
    tx: &mut Transaction<'_, Postgres>,
    actor_id: Uuid,
    key: &str,
    endpoint: &str,
    status: StatusCode,
    detail: &CreativeRecordDetail,
) -> Result<(), ApiError> {
    let body = serde_json::to_value(detail)
        .map_err(|e| ApiError::Internal(format!("serialize idempotency response: {e}")))?;
    sqlx::query(
        r#"
        INSERT INTO idempotency_keys (
            actor_id, idempotency_key, endpoint, response_status, response_body
        )
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (actor_id, idempotency_key) DO NOTHING
        "#,
    )
    .bind(actor_id)
    .bind(key)
    .bind(endpoint)
    .bind(i32::from(status.as_u16()))
    .bind(body)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[utoipa::path(
    post,
    path = "/api/v1/records",
    request_body = IntakePayload,
    responses(
        (status = 201, description = "Application submitted and council reference assigned", body = CreativeRecordDetail),
        (status = 400, description = "Validation error", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Not permitted for role", body = crate::error::ErrorBody),
        (status = 409, description = "Creative already has a record", body = crate::error::ErrorBody)
    )
)]
pub async fn create_record(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    headers: HeaderMap,
    Json(req): Json<IntakePayload>,
) -> Result<(StatusCode, Json<CreativeRecordDetail>), ApiError> {
    let idempotency_key = extract_idempotency_key(&headers);
    let actor = session.actor();
    let (
        intake_source,
        record_user_id,
        intake_site_id,
        intake_coordinator_id,
        account_state,
        allow_coord_mediated,
    ) = match session.user.role {
        Role::Creative => {
            if !can(&actor, Action::CreateSelfApplication, &Target::default()) {
                return Err(ApiError::Forbidden);
            }
            (
                "self_service",
                Some(session.user.id),
                None,
                None,
                "active",
                false,
            )
        }
        Role::Coordinator => {
            let Some(site_id) = session.user.site_id else {
                return Err(ApiError::Forbidden);
            };
            let target = Target {
                owner_user_id: None,
                site_id: Some(site_id),
            };
            if !can(&actor, Action::CreateAssistedApplication, &target) {
                return Err(ApiError::Forbidden);
            }
            (
                "assisted",
                None,
                Some(site_id),
                Some(session.user.id),
                "none",
                true,
            )
        }
        Role::Guest | Role::Council => return Err(ApiError::Forbidden),
    };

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
        allow_coordinator_mediated: allow_coord_mediated,
    })
    .map_err(ApiError::BadRequest)?;

    let followup_coordinator_id = if validated.followup_mode == "coordinator_mediated" {
        Some(session.user.id)
    } else {
        None
    };

    let skills_json = serde_json::to_value(&validated.skills)
        .map_err(|e| ApiError::Internal(format!("serialize skills: {e}")))?;
    let interests_json = serde_json::to_value(&validated.interests)
        .map_err(|e| ApiError::Internal(format!("serialize interests: {e}")))?;
    let evidence_json = serde_json::to_value(&validated.evidence_items)
        .map_err(|e| ApiError::Internal(format!("serialize evidence: {e}")))?;

    let mut tx = state.pool.begin().await?;

    if let Some(ref key) = idempotency_key {
        if let Some((status, replayed)) =
            find_idempotency_replay(&mut tx, session.user.id, key, "POST /api/v1/records").await?
        {
            return Ok((status, Json(replayed)));
        }
    }

    if let Some(uid) = record_user_id {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM creative_records WHERE user_id = $1)")
                .bind(uid)
                .fetch_one(&mut *tx)
                .await?;
        if exists {
            return Err(ApiError::Conflict(
                "You already have a creative record on file.".to_string(),
            ));
        }
    }

    let duplicate_flag: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM creative_records
            WHERE (lower(display_name) = lower($1) AND lower(general_location) = lower($2))
               OR (
                 $3::text IS NOT NULL
                 AND followup_channel IS NOT NULL
                 AND lower(followup_channel) = lower($3)
               )
        )
        "#,
    )
    .bind(&validated.display_name)
    .bind(&validated.general_location)
    .bind(&validated.followup_channel)
    .fetch_one(&mut *tx)
    .await?;

    let seq: i64 = sqlx::query_scalar("SELECT nextval('council_reference_seq')")
        .fetch_one(&mut *tx)
        .await?;
    let council_reference = format!("CCZ-{seq:04}");

    let insert_sql = format!(
        r#"
        INSERT INTO creative_records (
            user_id, council_reference, display_name, legal_name,
            domain, subsector, practice, skills, general_location, interests,
            followup_mode, followup_channel, followup_coordinator_id, evidence_items,
            intake_source, intake_site_id, intake_coordinator_id,
            acknowledged_info_use, account_state, app_state,
            duplicate_flag, opted_in, public_review_state
        )
        VALUES (
            $1, $2, $3, $4,
            $5, $6, $7, $8, $9, $10,
            $11, $12, $13, $14,
            $15, $16, $17,
            true, $18, 'received',
            $19, $20, 'not_submitted'
        )
        RETURNING {RECORD_COLUMNS}
        "#
    );

    let row = sqlx::query_as::<_, RecordRow>(&insert_sql)
        .bind(record_user_id)
        .bind(&council_reference)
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
        .bind(intake_source)
        .bind(intake_site_id)
        .bind(intake_coordinator_id)
        .bind(account_state)
        .bind(duplicate_flag)
        .bind(req.opted_in)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            if is_unique_violation(&err) {
                ApiError::Conflict("You already have a creative record on file.".to_string())
            } else {
                ApiError::Database(err)
            }
        })?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: intake_coordinator_id,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: row.id,
            action: "application_submitted",
            from_state: Some("draft"),
            to_state: Some("received"),
            reason: None,
        },
    )
    .await?;

    let detail = row.into_detail();
    if let Some(ref key) = idempotency_key {
        store_idempotency_response(
            &mut tx,
            session.user.id,
            key,
            "POST /api/v1/records",
            StatusCode::CREATED,
            &detail,
        )
        .await?;
    }

    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(detail)))
}

#[utoipa::path(
    get,
    path = "/api/v1/records/me",
    responses(
        (status = 200, description = "Creative home state: own record, audit history, and cases", body = CreativeHomeResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Only creative accounts have a personal record home", body = crate::error::ErrorBody)
    )
)]
pub async fn get_my_record(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<CreativeHomeResponse>, ApiError> {
    if session.user.role != Role::Creative {
        return Err(ApiError::Forbidden);
    }

    let select_sql = format!("SELECT {RECORD_COLUMNS} FROM creative_records WHERE user_id = $1");
    let row = sqlx::query_as::<_, RecordRow>(&select_sql)
        .bind(session.user.id)
        .fetch_optional(&state.pool)
        .await?;

    let Some(row) = row else {
        return Ok(Json(CreativeHomeResponse {
            record: None,
            history: Vec::new(),
            cases: Vec::new(),
        }));
    };

    let record_id = row.id;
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
    .bind(record_id)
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
    .bind(record_id)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(CreativeHomeResponse {
        record: Some(row.into_detail()),
        history: history_rows
            .into_iter()
            .map(AuditEventRow::into_dto)
            .collect(),
        cases: case_rows.into_iter().map(CaseRow::into_dto).collect(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/records/{id}",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    responses(
        (status = 200, description = "Creative record detail", body = CreativeRecordDetail),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Forbidden for current role or site", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody)
    )
)]
pub async fn get_record(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
) -> Result<Json<CreativeRecordDetail>, ApiError> {
    let select_sql = format!("SELECT {RECORD_COLUMNS} FROM creative_records WHERE id = $1");
    let row = sqlx::query_as::<_, RecordRow>(&select_sql)
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(ApiError::NotFound)?;

    let allowed = can(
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

    Ok(Json(row.into_detail()))
}

#[utoipa::path(
    patch,
    path = "/api/v1/records/{id}",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = UpdateRecordPayload,
    responses(
        (status = 200, description = "Creative record updated", body = CreativeRecordDetail),
        (status = 400, description = "Validation error", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Forbidden for current role or site", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Version conflict", body = crate::error::ErrorBody)
    )
)]
pub async fn update_record(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRecordPayload>,
) -> Result<Json<CreativeRecordDetail>, ApiError> {
    if !matches!(session.user.role, Role::Creative | Role::Coordinator) {
        return Err(ApiError::Forbidden);
    }

    let idempotency_key = extract_idempotency_key(&headers);
    let endpoint = format!("PATCH /api/v1/records/{id}");

    let mut tx = state.pool.begin().await?;

    if let Some(ref key) = idempotency_key {
        if let Some((_status, replayed)) =
            find_idempotency_replay(&mut tx, session.user.id, key, &endpoint).await?
        {
            return Ok(Json(replayed));
        }
    }

    let lock_sql =
        format!("SELECT {RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, RecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    let allowed = can(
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

    let allow_coord_mediated =
        row.intake_source == "assisted" || session.user.role == Role::Coordinator;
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
        allow_coordinator_mediated: allow_coord_mediated,
    })
    .map_err(ApiError::BadRequest)?;

    let followup_coordinator_id = if validated.followup_mode == "coordinator_mediated" {
        let coord = row.followup_coordinator_id.or(match session.user.role {
            Role::Coordinator => Some(session.user.id),
            _ => None,
        });
        let Some(coord_id) = coord else {
            return Err(ApiError::BadRequest(
                "No assigned coordinator is available for coordinator-mediated follow-up."
                    .to_string(),
            ));
        };
        Some(coord_id)
    } else {
        None
    };

    let new_opted_in = if session.user.role == Role::Coordinator {
        row.opted_in
    } else {
        req.opted_in.unwrap_or(row.opted_in)
    };

    let (new_app_state, refresh_receipt, new_update_pending, new_public_review_state, action) =
        if row.app_state == "changes_requested" {
            (
                "received".to_string(),
                true,
                row.update_pending,
                row.public_review_state.clone(),
                "application_resubmitted",
            )
        } else if row.app_state == "verified" {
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
                (
                    "verified".to_string(),
                    false,
                    true,
                    "pending".to_string(),
                    "profile_updated",
                )
            } else {
                (
                    "verified".to_string(),
                    false,
                    row.update_pending,
                    row.public_review_state.clone(),
                    "profile_updated",
                )
            }
        } else {
            (
                row.app_state.clone(),
                false,
                row.update_pending,
                row.public_review_state.clone(),
                "profile_updated",
            )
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
            opted_in = $13,
            app_state = $14,
            update_pending = $15,
            public_review_state = $16,
            latest_receipt_at = CASE WHEN $17 THEN now() ELSE latest_receipt_at END,
            version = version + 1,
            updated_at = now()
        WHERE id = $18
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
        .bind(new_opted_in)
        .bind(&new_app_state)
        .bind(new_update_pending)
        .bind(&new_public_review_state)
        .bind(refresh_receipt)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    let via_coordinator_id = if session.user.role == Role::Coordinator {
        Some(session.user.id)
    } else {
        None
    };

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action,
            from_state: Some(&row.app_state),
            to_state: Some(&new_app_state),
            reason: None,
        },
    )
    .await?;

    let detail = updated.into_detail();
    if let Some(ref key) = idempotency_key {
        store_idempotency_response(
            &mut tx,
            session.user.id,
            key,
            &endpoint,
            StatusCode::OK,
            &detail,
        )
        .await?;
    }

    tx.commit().await?;

    Ok(Json(detail))
}

#[utoipa::path(
    patch,
    path = "/api/v1/records/{id}/visibility",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = VisibilityPayload,
    responses(
        (status = 200, description = "Public visibility preference updated", body = CreativeRecordDetail),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Only the creative owner can change visibility", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody)
    )
)]
pub async fn set_visibility(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<VisibilityPayload>,
) -> Result<Json<CreativeRecordDetail>, ApiError> {
    if session.user.role != Role::Creative {
        return Err(ApiError::Forbidden);
    }

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, RecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    let allowed = can(
        &session.actor(),
        Action::UpdatePublicVisibility,
        &Target {
            owner_user_id: row.user_id,
            site_id: row.intake_site_id,
        },
    );
    if !allowed {
        return Err(ApiError::Forbidden);
    }

    let update_sql = format!(
        r#"
        UPDATE creative_records
        SET opted_in = $1,
            updated_at = now()
        WHERE id = $2
        RETURNING {RECORD_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, RecordRow>(&update_sql)
        .bind(req.opted_in)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    let from_state = if row.opted_in {
        "opted_in"
    } else {
        "opted_out"
    };
    let to_state = if req.opted_in {
        "opted_in"
    } else {
        "opted_out"
    };

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action: "visibility_changed",
            from_state: Some(from_state),
            to_state: Some(to_state),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;

    Ok(Json(updated.into_detail()))
}

#[utoipa::path(
    post,
    path = "/api/v1/records/{id}/cases",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = CreateCasePayload,
    responses(
        (status = 201, description = "Review or withdrawal case created", body = CaseDto),
        (status = 400, description = "Invalid case kind, reason, or state", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Forbidden for current role or site", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Duplicate open human-review case", body = crate::error::ErrorBody)
    )
)]
pub async fn create_case(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateCasePayload>,
) -> Result<(StatusCode, Json<CaseDto>), ApiError> {
    if !matches!(session.user.role, Role::Creative | Role::Coordinator) {
        return Err(ApiError::Forbidden);
    }

    let kind = req.kind.trim();
    if !matches!(kind, "human_review" | "withdrawal" | "profile_correction") {
        return Err(ApiError::BadRequest(
            "Case kind must be human_review, withdrawal, or profile_correction.".to_string(),
        ));
    }

    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(ApiError::BadRequest(
            "Provide a reason for this request.".to_string(),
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

    let allowed = can(
        &session.actor(),
        Action::RequestCase,
        &Target {
            owner_user_id: row.user_id,
            site_id: row.intake_site_id,
        },
    );
    if !allowed {
        return Err(ApiError::Forbidden);
    }

    if kind == "human_review" {
        if row.app_state != "declined" {
            return Err(ApiError::BadRequest(
                "Human review can only be requested for a declined application.".to_string(),
            ));
        }
        let open_exists: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM cases
                WHERE creative_record_id = $1
                  AND kind = 'human_review'
                  AND state = 'open'
            )
            "#,
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if open_exists {
            return Err(ApiError::Conflict(
                "A human-review request is already open for this record.".to_string(),
            ));
        }
    }

    if kind == "withdrawal" {
        sqlx::query(
            r#"
            UPDATE creative_records
            SET opted_in = false,
                updated_at = now()
            WHERE id = $1
            "#,
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }

    let via_coordinator_id = if session.user.role == Role::Coordinator {
        Some(session.user.id)
    } else {
        None
    };

    let case_row = sqlx::query_as::<_, CaseRow>(
        r#"
        INSERT INTO cases (
            creative_record_id, kind, state,
            requested_by_user_id, via_coordinator_id, reason
        )
        VALUES ($1, $2, 'open', $3, $4, $5)
        RETURNING id, creative_record_id, referral_id, kind, state, reason,
                  resolution_note, resolved_at, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(kind)
    .bind(session.user.id)
    .bind(via_coordinator_id)
    .bind(reason)
    .fetch_one(&mut *tx)
    .await?;

    let action = match kind {
        "human_review" => "human_review_requested",
        "withdrawal" => "withdrawal_requested",
        _ => "profile_correction_requested",
    };

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action,
            from_state: Some(&row.app_state),
            to_state: Some("open"),
            reason: Some(reason),
        },
    )
    .await?;

    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(case_row.into_dto())))
}

#[derive(sqlx::FromRow)]
struct ExportAccountRow {
    id: Uuid,
    email: Option<String>,
    display_name: String,
    role: String,
    created_at: DateTime<Utc>,
}

#[utoipa::path(
    get,
    path = "/api/v1/records/me/export",
    responses(
        (status = 200, description = "RA 10173 subject data access export (excludes council internal notes)", body = CreativeDataExportDto),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Only creative accounts have personal data exports", body = crate::error::ErrorBody)
    )
)]
pub async fn export_my_data(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<CreativeDataExportDto>, ApiError> {
    if session.user.role != Role::Creative {
        return Err(ApiError::Forbidden);
    }

    let account_row = sqlx::query_as::<_, ExportAccountRow>(
        r#"
        SELECT id, email, display_name, role, created_at
        FROM users
        WHERE id = $1
        "#,
    )
    .bind(session.user.id)
    .fetch_one(&state.pool)
    .await?;

    let select_sql = format!("SELECT {RECORD_COLUMNS} FROM creative_records WHERE user_id = $1");
    let record_row = sqlx::query_as::<_, RecordRow>(&select_sql)
        .bind(session.user.id)
        .fetch_optional(&state.pool)
        .await?;

    let record_id = record_row.as_ref().map(|r| r.id);
    let record_detail = record_row.map(RecordRow::into_detail);

    let upload_rows = sqlx::query_as::<_, UploadRow>(
        r#"
        SELECT id, owner_user_id, creative_record_id, object_key, original_filename,
               content_type, size_bytes, exif_stripped, approved_for_public, created_at
        FROM evidence_uploads
        WHERE taken_down_at IS NULL
          AND (owner_user_id = $1 OR ($2::uuid IS NOT NULL AND creative_record_id = $2))
        ORDER BY created_at DESC
        "#,
    )
    .bind(session.user.id)
    .bind(record_id)
    .fetch_all(&state.pool)
    .await?;

    let referrals = if let Some(rid) = record_id {
        let ref_sql =
            format!("{REFERRAL_SELECT} WHERE r.creative_record_id = $1 ORDER BY r.created_at DESC");
        sqlx::query_as::<_, ReferralJoinRow>(&ref_sql)
            .bind(rid)
            .fetch_all(&state.pool)
            .await?
            .into_iter()
            .map(ReferralJoinRow::into_dto)
            .collect()
    } else {
        Vec::new()
    };

    let cases = if let Some(rid) = record_id {
        sqlx::query_as::<_, CaseRow>(
            r#"
            SELECT id, creative_record_id, referral_id, kind, state, reason,
                   resolution_note, resolved_at, created_at, updated_at
            FROM cases
            WHERE creative_record_id = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(rid)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(CaseRow::into_dto)
        .collect()
    } else {
        Vec::new()
    };

    let audit_history = if let Some(rid) = record_id {
        sqlx::query_as::<_, AuditEventRow>(
            r#"
            SELECT id, actor_id, actor_role, via_coordinator_id, entity_type,
                   entity_id, action, from_state, to_state, reason, created_at
            FROM audit_events
            WHERE action NOT IN ('internal_notes_updated', 'duplicate_cleared', 'duplicate_linked')
              AND (
                (entity_type = 'creative_record' AND entity_id = $1)
                OR (
                  entity_type = 'referral'
                  AND entity_id IN (SELECT id FROM referrals WHERE creative_record_id = $1)
                )
                OR (
                  entity_type = 'case'
                  AND entity_id IN (SELECT id FROM cases WHERE creative_record_id = $1)
                )
              )
            ORDER BY id DESC
            LIMIT 100
            "#,
        )
        .bind(rid)
        .fetch_all(&state.pool)
        .await?
        .into_iter()
        .map(AuditEventRow::into_dto)
        .collect()
    } else {
        Vec::new()
    };

    let mut tx = state.pool.begin().await?;
    let (entity_type, entity_id) = match record_id {
        Some(rid) => (AuditEntityType::CreativeRecord, rid),
        None => (AuditEntityType::Account, session.user.id),
    };
    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type,
            entity_id,
            action: "data_export_requested",
            from_state: None,
            to_state: None,
            reason: None,
        },
    )
    .await?;
    tx.commit().await?;

    let notice = "RA 10173 Subject Data Access Export — includes your account, creative record, uploaded files, referrals, cases, and visible history. Council-only internal notes are excluded.";
    Ok(Json(CreativeDataExportDto {
        exported_at: Utc::now(),
        notice: notice.to_string(),
        account: ExportAccountDto {
            id: account_row.id,
            email: account_row.email,
            display_name: account_row.display_name,
            role: account_row.role,
            created_at: account_row.created_at,
        },
        record: record_detail,
        uploads: upload_rows.into_iter().map(UploadRow::into_dto).collect(),
        referrals,
        cases,
        audit_history,
    }))
}
