use axum::extract::{Path, Query, State};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::AuthenticatedSession;
use crate::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use crate::domain::policy::Role;
use crate::domain::records::{is_listed, public_content_fingerprint, EvidenceItem};
use crate::error::ApiError;
use crate::jobs::enqueue_user_email_notification;
use crate::routes::records::{
    AuditEventDto, AuditEventRow, CaseDto, CaseRow, CreativeRecordDetail,
};
use crate::routes::AppState;

const OVERDUE_DAYS: i64 = 5;

const COUNCIL_RECORD_COLUMNS: &str = r#"
    id, user_id, council_reference, display_name, legal_name,
    domain, subsector, practice, skills, general_location, interests,
    followup_mode, followup_channel, followup_coordinator_id, evidence_items,
    intake_source, intake_site_id, intake_coordinator_id,
    acknowledged_info_use, internal_notes, account_state, version, app_state,
    received_at, latest_receipt_at, duplicate_flag, duplicate_linked_to_id,
    update_pending, update_reason, opted_in, public_review_state,
    approved_public_fingerprint, anonymized_at, created_at, updated_at
"#;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/council/queue", get(list_queue))
        .route("/api/v1/council/records/{id}", get(get_council_record))
        .route(
            "/api/v1/council/records/{id}/notes",
            patch(update_internal_notes),
        )
        .route(
            "/api/v1/council/records/{id}/start-review",
            post(start_review),
        )
        .route("/api/v1/council/records/{id}/approve", post(approve_record))
        .route(
            "/api/v1/council/records/{id}/request-changes",
            post(request_changes),
        )
        .route("/api/v1/council/records/{id}/decline", post(decline_record))
        .route(
            "/api/v1/council/records/{id}/public-review",
            post(review_public_content),
        )
        .route(
            "/api/v1/council/records/{id}/resolve-duplicate",
            post(resolve_duplicate),
        )
        .route(
            "/api/v1/council/records/{id}/anonymize",
            post(anonymize_record),
        )
        .route("/api/v1/council/cases/{id}/resolve", post(resolve_case))
        .route("/api/v1/council/jobs", get(list_jobs))
        .route("/api/v1/council/jobs/{id}/retry", post(retry_job))
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct JobSummaryDto {
    pub id: i64,
    pub kind: String,
    pub state: String,
    pub attempts: i32,
    pub max_attempts: i32,
    pub run_after: DateTime<Utc>,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct JobSummaryRow {
    id: i64,
    kind: String,
    state: String,
    attempts: i32,
    max_attempts: i32,
    run_after: DateTime<Utc>,
    last_error: Option<String>,
    created_at: DateTime<Utc>,
    completed_at: Option<DateTime<Utc>>,
}

#[utoipa::path(
    get,
    path = "/api/v1/council/jobs",
    responses(
        (status = 200, description = "Recent background notification job statuses (no raw PII payload)", body = [JobSummaryDto]),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn list_jobs(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<Vec<JobSummaryDto>>, ApiError> {
    require_council(&session)?;

    let rows = sqlx::query_as::<_, JobSummaryRow>(
        r#"
        SELECT id, kind, state, attempts, max_attempts,
               run_after, last_error, created_at, completed_at
        FROM jobs
        ORDER BY id DESC
        LIMIT 50
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| JobSummaryDto {
            id: r.id,
            kind: r.kind,
            state: r.state,
            attempts: r.attempts,
            max_attempts: r.max_attempts,
            run_after: r.run_after,
            last_error: r.last_error,
            created_at: r.created_at,
            completed_at: r.completed_at,
        })
        .collect();

    Ok(Json(items))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/jobs/{id}/retry",
    params(
        ("id" = i64, Path, description = "Dead-letter job ID")
    ),
    responses(
        (status = 200, description = "Dead-letter job reset to queued for retry", body = JobSummaryDto),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Job not found", body = crate::error::ErrorBody),
        (status = 409, description = "Only dead_letter jobs can be retried", body = crate::error::ErrorBody)
    )
)]
pub async fn retry_job(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(job_id): Path<i64>,
) -> Result<Json<JobSummaryDto>, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let current = sqlx::query_as::<_, JobSummaryRow>(
        r#"
        SELECT id, kind, state, attempts, max_attempts,
               run_after, last_error, created_at, completed_at
        FROM jobs
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(job_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;

    if current.state != "dead_letter" {
        return Err(ApiError::Conflict(
            "Only dead-letter jobs can be retried.".to_string(),
        ));
    }

    let updated = sqlx::query_as::<_, JobSummaryRow>(
        r#"
        UPDATE jobs
        SET state = 'queued',
            attempts = 0,
            run_after = now(),
            last_error = NULL,
            locked_at = NULL,
            completed_at = NULL
        WHERE id = $1
        RETURNING id, kind, state, attempts, max_attempts,
                  run_after, last_error, created_at, completed_at
        "#,
    )
    .bind(job_id)
    .fetch_one(&mut *tx)
    .await?;

    let reason = format!("job:{job_id}");
    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Account,
            entity_id: session.user.id,
            action: "job_retried",
            from_state: Some("dead_letter"),
            to_state: Some("queued"),
            reason: Some(&reason),
        },
    )
    .await?;

    tx.commit().await?;

    Ok(Json(JobSummaryDto {
        id: updated.id,
        kind: updated.kind,
        state: updated.state,
        attempts: updated.attempts,
        max_attempts: updated.max_attempts,
        run_after: updated.run_after,
        last_error: updated.last_error,
        created_at: updated.created_at,
        completed_at: updated.completed_at,
    }))
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CouncilRecordDetail {
    #[serde(flatten)]
    pub base: CreativeRecordDetail,
    pub internal_notes: String,
    pub is_overdue: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CouncilQueueItem {
    pub record: CouncilRecordDetail,
    pub open_case_count: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LinkedRecordHistory {
    pub record: CouncilRecordDetail,
    pub history: Vec<AuditEventDto>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CouncilRecordResponse {
    pub record: CouncilRecordDetail,
    pub history: Vec<AuditEventDto>,
    pub cases: Vec<CaseDto>,
    pub linked_records: Vec<LinkedRecordHistory>,
}

#[derive(Debug, Deserialize)]
pub struct CouncilQueueQuery {
    pub filter: Option<String>,
    pub q: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AnonymizeRecordResponse {
    pub id: Uuid,
    pub anonymized_at: DateTime<Utc>,
    pub reason: String,
    pub uploads_deleted: i64,
    pub sessions_revoked: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CouncilNotesPayload {
    pub internal_notes: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApproveRecordPayload {
    pub approve_public_content: Option<bool>,
    pub public_changes_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReasonPayload {
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicReviewPayload {
    pub decision: String,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResolveDuplicatePayload {
    pub resolution: String,
    pub target_record_id: Option<Uuid>,
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResolveCasePayload {
    pub outcome: String,
    pub resolution_note: String,
}

#[derive(sqlx::FromRow)]
struct CouncilRecordRow {
    id: Uuid,
    user_id: Option<Uuid>,
    council_reference: Option<String>,
    display_name: String,
    legal_name: String,
    domain: String,
    subsector: String,
    practice: String,
    skills: Value,
    general_location: String,
    interests: Value,
    followup_mode: String,
    followup_channel: Option<String>,
    followup_coordinator_id: Option<Uuid>,
    evidence_items: Value,
    intake_source: String,
    intake_site_id: Option<Uuid>,
    intake_coordinator_id: Option<Uuid>,
    acknowledged_info_use: bool,
    internal_notes: String,
    account_state: String,
    version: i32,
    app_state: String,
    received_at: DateTime<Utc>,
    latest_receipt_at: DateTime<Utc>,
    duplicate_flag: bool,
    duplicate_linked_to_id: Option<Uuid>,
    update_pending: bool,
    update_reason: Option<String>,
    opted_in: bool,
    public_review_state: String,
    approved_public_fingerprint: Option<String>,
    anonymized_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct CouncilQueueRow {
    #[sqlx(flatten)]
    record: CouncilRecordRow,
    open_case_count: i64,
}

impl CouncilRecordRow {
    fn compute_fingerprint(&self) -> String {
        let skills: Vec<String> = serde_json::from_value(self.skills.clone()).unwrap_or_default();
        let evidence: Vec<EvidenceItem> =
            serde_json::from_value(self.evidence_items.clone()).unwrap_or_default();
        public_content_fingerprint(
            &self.display_name,
            &self.domain,
            &self.subsector,
            &self.practice,
            &skills,
            &self.general_location,
            &evidence,
        )
    }

    fn into_detail(self) -> CouncilRecordDetail {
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
        let overdue_cutoff = Utc::now() - Duration::days(OVERDUE_DAYS);
        let is_overdue = matches!(self.app_state.as_str(), "received" | "under_review")
            && self.latest_receipt_at <= overdue_cutoff;
        let _ = self.approved_public_fingerprint;

        CouncilRecordDetail {
            base: CreativeRecordDetail {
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
            },
            internal_notes: self.internal_notes,
            is_overdue,
        }
    }
}

fn require_council(session: &AuthenticatedSession) -> Result<(), ApiError> {
    if session.user.role != Role::Council {
        return Err(ApiError::Forbidden);
    }
    Ok(())
}

fn clean_opt(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

async fn load_record_history(pool: &PgPool, id: Uuid) -> Result<Vec<AuditEventDto>, ApiError> {
    let rows = sqlx::query_as::<_, AuditEventRow>(
        r#"
        SELECT id, actor_id, actor_role, via_coordinator_id, entity_type,
               entity_id, action, from_state, to_state, reason, created_at
        FROM audit_events
        WHERE entity_type = 'creative_record'
          AND entity_id = $1
        ORDER BY id DESC
        LIMIT 50
        "#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(AuditEventRow::into_dto).collect())
}

async fn load_council_record_response(
    pool: &PgPool,
    id: Uuid,
) -> Result<CouncilRecordResponse, ApiError> {
    let sql = format!("SELECT {COUNCIL_RECORD_COLUMNS} FROM creative_records WHERE id = $1");
    let row = sqlx::query_as::<_, CouncilRecordRow>(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(ApiError::NotFound)?;

    let linked_target = row.duplicate_linked_to_id;
    let history = load_record_history(pool, id).await?;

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
    .fetch_all(pool)
    .await?;

    let linked_sql = format!(
        r#"
        SELECT {COUNCIL_RECORD_COLUMNS}
        FROM creative_records
        WHERE duplicate_linked_to_id = $1
           OR ($2::uuid IS NOT NULL AND id = $2)
        ORDER BY created_at ASC
        "#
    );
    let linked_rows = sqlx::query_as::<_, CouncilRecordRow>(&linked_sql)
        .bind(id)
        .bind(linked_target)
        .fetch_all(pool)
        .await?;

    let mut linked_records = Vec::with_capacity(linked_rows.len());
    for linked_row in linked_rows {
        let linked_id = linked_row.id;
        let linked_history = load_record_history(pool, linked_id).await?;
        linked_records.push(LinkedRecordHistory {
            record: linked_row.into_detail(),
            history: linked_history,
        });
    }

    Ok(CouncilRecordResponse {
        record: row.into_detail(),
        history,
        cases: case_rows.into_iter().map(CaseRow::into_dto).collect(),
        linked_records,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/council/queue",
    responses(
        (status = 200, description = "Council review queue with open case counts", body = [CouncilQueueItem]),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn list_queue(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(query): Query<CouncilQueueQuery>,
) -> Result<Json<Vec<CouncilQueueItem>>, ApiError> {
    require_council(&session)?;

    let filter = match clean_opt(query.filter.as_deref()) {
        Some(f)
            if matches!(
                f,
                "all"
                    | "pending"
                    | "updates"
                    | "cases"
                    | "duplicates"
                    | "overdue"
                    | "verified"
                    | "declined"
            ) =>
        {
            f
        }
        _ => "all",
    };

    let sql = format!(
        r#"
        WITH open_cases AS (
            SELECT creative_record_id, count(*)::bigint AS open_count
            FROM cases
            WHERE state = 'open'
            GROUP BY creative_record_id
        )
        SELECT {COUNCIL_RECORD_COLUMNS},
               COALESCE(open_cases.open_count, 0) AS open_case_count
        FROM creative_records
        LEFT JOIN open_cases ON open_cases.creative_record_id = creative_records.id
        WHERE (
            $1::text IS NULL
            OR display_name ILIKE '%' || $1 || '%'
            OR council_reference ILIKE '%' || $1 || '%'
            OR practice ILIKE '%' || $1 || '%'
        )
        AND (
            $2 = 'all'
            OR ($2 = 'pending' AND app_state IN ('received', 'under_review'))
            OR ($2 = 'updates' AND update_pending = true)
            OR ($2 = 'cases' AND COALESCE(open_cases.open_count, 0) > 0)
            OR ($2 = 'duplicates' AND (duplicate_flag = true OR duplicate_linked_to_id IS NOT NULL))
            OR ($2 = 'overdue' AND app_state IN ('received', 'under_review') AND latest_receipt_at <= now() - interval '5 days')
            OR ($2 = 'verified' AND app_state = 'verified')
            OR ($2 = 'declined' AND app_state = 'declined')
        )
        ORDER BY latest_receipt_at DESC
        LIMIT 200
        "#
    );

    let rows = sqlx::query_as::<_, CouncilQueueRow>(&sql)
        .bind(clean_opt(query.q.as_deref()))
        .bind(filter)
        .fetch_all(&state.pool)
        .await?;

    let items = rows
        .into_iter()
        .map(|row| CouncilQueueItem {
            record: row.record.into_detail(),
            open_case_count: row.open_case_count,
        })
        .collect();

    Ok(Json(items))
}

#[utoipa::path(
    get,
    path = "/api/v1/council/records/{id}",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    responses(
        (status = 200, description = "Council record detail with history, cases, and linked duplicate records", body = CouncilRecordResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody)
    )
)]
pub async fn get_council_record(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
) -> Result<Json<CouncilRecordResponse>, ApiError> {
    require_council(&session)?;
    let response = load_council_record_response(&state.pool, id).await?;
    Ok(Json(response))
}

#[utoipa::path(
    patch,
    path = "/api/v1/council/records/{id}/notes",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = CouncilNotesPayload,
    responses(
        (status = 200, description = "Internal council notes updated", body = CouncilRecordDetail),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody)
    )
)]
pub async fn update_internal_notes(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<CouncilNotesPayload>,
) -> Result<Json<CouncilRecordDetail>, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {COUNCIL_RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilRecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    let update_sql = format!(
        r#"
        UPDATE creative_records
        SET internal_notes = $1,
            updated_at = now()
        WHERE id = $2
        RETURNING {COUNCIL_RECORD_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilRecordRow>(&update_sql)
        .bind(req.internal_notes.trim())
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action: "internal_notes_updated",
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
    path = "/api/v1/council/records/{id}/start-review",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    responses(
        (status = 200, description = "Application moved to under_review", body = CouncilRecordDetail),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Application is not in received state", body = crate::error::ErrorBody)
    )
)]
pub async fn start_review(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
) -> Result<Json<CouncilRecordDetail>, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {COUNCIL_RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilRecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if row.app_state != "received" {
        return Err(ApiError::Conflict(
            "Only received applications can be moved into review.".to_string(),
        ));
    }

    let update_sql = format!(
        r#"
        UPDATE creative_records
        SET app_state = 'under_review',
            updated_at = now()
        WHERE id = $1
        RETURNING {COUNCIL_RECORD_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilRecordRow>(&update_sql)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action: "review_started",
            from_state: Some("received"),
            to_state: Some("under_review"),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(Json(updated.into_detail()))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/records/{id}/approve",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = ApproveRecordPayload,
    responses(
        (status = 200, description = "Application verified", body = CouncilRecordDetail),
        (status = 400, description = "Missing public changes reason", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Record not under_review or blocked by duplicate flag/link", body = crate::error::ErrorBody)
    )
)]
pub async fn approve_record(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ApproveRecordPayload>,
) -> Result<Json<CouncilRecordDetail>, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {COUNCIL_RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilRecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if row.app_state != "under_review" {
        return Err(ApiError::Conflict(
            "Start review before approving this application.".to_string(),
        ));
    }
    if row.duplicate_flag || row.duplicate_linked_to_id.is_some() {
        return Err(ApiError::Conflict(
            "Resolve the duplicate flag or link before approving this record.".to_string(),
        ));
    }

    let approve_public = req.approve_public_content.unwrap_or(true);
    let trimmed_reason = clean_opt(req.public_changes_reason.as_deref());
    let needs_public_changes = !approve_public || trimmed_reason.is_some();

    let (public_review_state, update_pending, update_reason, approved_fp) = if needs_public_changes
    {
        let Some(reason) = trimmed_reason else {
            return Err(ApiError::BadRequest(
                "Provide a reason when withholding public content approval.".to_string(),
            ));
        };
        ("changes_needed", true, Some(reason.to_string()), None)
    } else {
        ("approved", false, None, Some(row.compute_fingerprint()))
    };

    let update_sql = format!(
        r#"
        UPDATE creative_records
        SET app_state = 'verified',
            last_confirmed_at = now(),
            public_review_state = $1,
            update_pending = $2,
            update_reason = $3,
            approved_public_fingerprint = $4,
            updated_at = now()
        WHERE id = $5
        RETURNING {COUNCIL_RECORD_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilRecordRow>(&update_sql)
        .bind(public_review_state)
        .bind(update_pending)
        .bind(&update_reason)
        .bind(&approved_fp)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action: "application_verified",
            from_state: Some("under_review"),
            to_state: Some("verified"),
            reason: update_reason.as_deref(),
        },
    )
    .await?;

    enqueue_user_email_notification(
        &mut tx,
        row.user_id,
        "JUNTO: Your creative record has been verified",
        "Your creative record passed council membership checks. Sign in to JUNTO to view your status and opportunities.",
    )
    .await?;

    tx.commit().await?;
    Ok(Json(updated.into_detail()))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/records/{id}/request-changes",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = ReasonPayload,
    responses(
        (status = 200, description = "Changes requested from creative", body = CouncilRecordDetail),
        (status = 400, description = "Reason is required", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Record is not under_review", body = crate::error::ErrorBody)
    )
)]
pub async fn request_changes(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ReasonPayload>,
) -> Result<Json<CouncilRecordDetail>, ApiError> {
    require_council(&session)?;
    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(ApiError::BadRequest(
            "Provide a clear reason when requesting changes.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {COUNCIL_RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilRecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if row.app_state != "under_review" {
        return Err(ApiError::Conflict(
            "Only applications under review can have changes requested.".to_string(),
        ));
    }

    let update_sql = format!(
        r#"
        UPDATE creative_records
        SET app_state = 'changes_requested',
            updated_at = now()
        WHERE id = $1
        RETURNING {COUNCIL_RECORD_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilRecordRow>(&update_sql)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action: "changes_requested",
            from_state: Some("under_review"),
            to_state: Some("changes_requested"),
            reason: Some(reason),
        },
    )
    .await?;

    enqueue_user_email_notification(
        &mut tx,
        row.user_id,
        "JUNTO: Changes requested on your application",
        "The council requested updates to your creative application. Sign in to JUNTO to review the feedback and resubmit.",
    )
    .await?;

    tx.commit().await?;
    Ok(Json(updated.into_detail()))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/records/{id}/decline",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = ReasonPayload,
    responses(
        (status = 200, description = "Application declined", body = CouncilRecordDetail),
        (status = 400, description = "Reason is required", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Record is not under_review", body = crate::error::ErrorBody)
    )
)]
pub async fn decline_record(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ReasonPayload>,
) -> Result<Json<CouncilRecordDetail>, ApiError> {
    require_council(&session)?;
    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(ApiError::BadRequest(
            "Provide a clear reason when declining an application.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {COUNCIL_RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilRecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if row.app_state != "under_review" {
        return Err(ApiError::Conflict(
            "Only applications under review can be declined.".to_string(),
        ));
    }

    let update_sql = format!(
        r#"
        UPDATE creative_records
        SET app_state = 'declined',
            opted_in = false,
            updated_at = now()
        WHERE id = $1
        RETURNING {COUNCIL_RECORD_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilRecordRow>(&update_sql)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action: "application_declined",
            from_state: Some("under_review"),
            to_state: Some("declined"),
            reason: Some(reason),
        },
    )
    .await?;

    enqueue_user_email_notification(
        &mut tx,
        row.user_id,
        "JUNTO: Update on your creative application",
        "Your application was not approved at this time. Sign in to JUNTO to read the reason or request a human review.",
    )
    .await?;

    tx.commit().await?;
    Ok(Json(updated.into_detail()))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/records/{id}/public-review",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = PublicReviewPayload,
    responses(
        (status = 200, description = "Public content review decision recorded", body = CouncilRecordDetail),
        (status = 400, description = "Invalid decision or missing reason", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Record must be verified first", body = crate::error::ErrorBody)
    )
)]
pub async fn review_public_content(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<PublicReviewPayload>,
) -> Result<Json<CouncilRecordDetail>, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {COUNCIL_RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilRecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if row.app_state != "verified" {
        return Err(ApiError::Conflict(
            "Public content review is only available for verified records.".to_string(),
        ));
    }

    let decision = req.decision.trim();
    let (public_review_state, update_pending, update_reason, approved_fp, action) = match decision {
        "approve" => (
            "approved",
            false,
            None,
            Some(row.compute_fingerprint()),
            "public_content_approved",
        ),
        "request_changes" => {
            let Some(reason) = clean_opt(req.reason.as_deref()) else {
                return Err(ApiError::BadRequest(
                    "Provide a reason when requesting public content changes.".to_string(),
                ));
            };
            (
                "changes_needed",
                true,
                Some(reason.to_string()),
                None,
                "public_content_changes_requested",
            )
        }
        _ => {
            return Err(ApiError::BadRequest(
                "Decision must be approve or request_changes.".to_string(),
            ));
        }
    };

    let update_sql = format!(
        r#"
        UPDATE creative_records
        SET public_review_state = $1,
            update_pending = $2,
            update_reason = $3,
            approved_public_fingerprint = $4,
            updated_at = now()
        WHERE id = $5
        RETURNING {COUNCIL_RECORD_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilRecordRow>(&update_sql)
        .bind(public_review_state)
        .bind(update_pending)
        .bind(&update_reason)
        .bind(&approved_fp)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action,
            from_state: Some(&row.public_review_state),
            to_state: Some(public_review_state),
            reason: update_reason.as_deref(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(Json(updated.into_detail()))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/records/{id}/resolve-duplicate",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = ResolveDuplicatePayload,
    responses(
        (status = 200, description = "Duplicate flag resolved", body = CouncilRecordDetail),
        (status = 400, description = "Invalid resolution, target, or reason", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Record or target not found", body = crate::error::ErrorBody),
        (status = 409, description = "Target record is itself a linked alias", body = crate::error::ErrorBody)
    )
)]
pub async fn resolve_duplicate(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ResolveDuplicatePayload>,
) -> Result<Json<CouncilRecordDetail>, ApiError> {
    require_council(&session)?;
    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(ApiError::BadRequest(
            "Provide a reason for this duplicate resolution.".to_string(),
        ));
    }

    let resolution = req.resolution.trim();
    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {COUNCIL_RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilRecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    let (linked_to, new_opted_in, action, to_state) = match resolution {
        "not_duplicate" => (None, row.opted_in, "duplicate_cleared", "not_duplicate"),
        "link_to_existing" => {
            let Some(target_id) = req.target_record_id else {
                return Err(ApiError::BadRequest(
                    "Provide targetRecordId when linking a duplicate record.".to_string(),
                ));
            };
            if target_id == id {
                return Err(ApiError::BadRequest(
                    "A record cannot be linked to itself.".to_string(),
                ));
            }
            let target_linked: Option<Option<Uuid>> = sqlx::query_scalar(
                "SELECT duplicate_linked_to_id FROM creative_records WHERE id = $1 FOR UPDATE",
            )
            .bind(target_id)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(target_parent) = target_linked else {
                return Err(ApiError::NotFound);
            };
            if target_parent.is_some() {
                return Err(ApiError::Conflict(
                    "Cannot link to a record that is itself a linked alias.".to_string(),
                ));
            }
            (Some(target_id), false, "duplicate_linked", "linked")
        }
        _ => {
            return Err(ApiError::BadRequest(
                "Resolution must be not_duplicate or link_to_existing.".to_string(),
            ));
        }
    };

    let update_sql = format!(
        r#"
        UPDATE creative_records
        SET duplicate_flag = false,
            duplicate_linked_to_id = COALESCE($1, duplicate_linked_to_id),
            opted_in = $2,
            updated_at = now()
        WHERE id = $3
        RETURNING {COUNCIL_RECORD_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilRecordRow>(&update_sql)
        .bind(linked_to)
        .bind(new_opted_in)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action,
            from_state: Some("duplicate_flagged"),
            to_state: Some(to_state),
            reason: Some(reason),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(Json(updated.into_detail()))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/cases/{id}/resolve",
    params(
        ("id" = Uuid, Path, description = "Case ID")
    ),
    request_body = ResolveCasePayload,
    responses(
        (status = 200, description = "Case resolved and updated council record returned", body = CouncilRecordResponse),
        (status = 400, description = "Invalid outcome or empty resolution note", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Case not found", body = crate::error::ErrorBody),
        (status = 409, description = "Case is already resolved", body = crate::error::ErrorBody)
    )
)]
pub async fn resolve_case(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(case_id): Path<Uuid>,
    Json(req): Json<ResolveCasePayload>,
) -> Result<Json<CouncilRecordResponse>, ApiError> {
    require_council(&session)?;

    let outcome = req.outcome.trim();
    if !matches!(outcome, "reopen_review" | "uphold_decline" | "resolved") {
        return Err(ApiError::BadRequest(
            "Outcome must be reopen_review, uphold_decline, or resolved.".to_string(),
        ));
    }
    let note = req.resolution_note.trim();
    if note.is_empty() {
        return Err(ApiError::BadRequest(
            "Provide a resolution note before resolving this case.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let case_row = sqlx::query_as::<_, CaseRow>(
        r#"
        SELECT id, creative_record_id, referral_id, kind, state, reason,
               resolution_note, resolved_at, created_at, updated_at
        FROM cases
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(case_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;

    if case_row.state != "open" {
        return Err(ApiError::Conflict(
            "This case is already resolved.".to_string(),
        ));
    }

    let record_id = case_row.creative_record_id;
    let record_state: String =
        sqlx::query_scalar("SELECT app_state FROM creative_records WHERE id = $1 FOR UPDATE")
            .bind(record_id)
            .fetch_one(&mut *tx)
            .await?;

    sqlx::query(
        r#"
        UPDATE cases
        SET state = 'resolved',
            resolution_note = $1,
            resolved_by_user_id = $2,
            resolved_at = now(),
            updated_at = now()
        WHERE id = $3
        "#,
    )
    .bind(note)
    .bind(session.user.id)
    .bind(case_id)
    .execute(&mut *tx)
    .await?;

    let (action, from_state, to_state) =
        if case_row.kind == "human_review" && outcome == "reopen_review" {
            if record_state == "declined" {
                sqlx::query(
                    r#"
                    UPDATE creative_records
                    SET app_state = 'under_review',
                        updated_at = now()
                    WHERE id = $1
                    "#,
                )
                .bind(record_id)
                .execute(&mut *tx)
                .await?;
            }
            ("review_reopened", record_state.as_str(), "under_review")
        } else if case_row.kind == "human_review" && outcome == "uphold_decline" {
            ("decline_upheld", record_state.as_str(), "declined")
        } else {
            ("case_resolved", "open", "resolved")
        };

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: record_id,
            action,
            from_state: Some(from_state),
            to_state: Some(to_state),
            reason: Some(note),
        },
    )
    .await?;

    tx.commit().await?;

    let response = load_council_record_response(&state.pool, record_id).await?;
    Ok(Json(response))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/records/{id}/anonymize",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    request_body = ReasonPayload,
    responses(
        (status = 200, description = "Creative record and linked personal data anonymized under RA 10173", body = AnonymizeRecordResponse),
        (status = 400, description = "Reason is required", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Already anonymized or missing withdrawal case", body = crate::error::ErrorBody)
    )
)]
pub async fn anonymize_record(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ReasonPayload>,
) -> Result<Json<AnonymizeRecordResponse>, ApiError> {
    require_council(&session)?;

    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(ApiError::BadRequest(
            "Provide an audit reason before anonymizing this record.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let lock_sql =
        format!("SELECT {COUNCIL_RECORD_COLUMNS} FROM creative_records WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilRecordRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if row.anonymized_at.is_some() {
        return Err(ApiError::Conflict(
            "This creative record has already been anonymized.".to_string(),
        ));
    }

    let has_withdrawal: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM cases
            WHERE creative_record_id = $1
              AND kind = 'withdrawal'
        )
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if !has_withdrawal {
        return Err(ApiError::Conflict(
            "Open a withdrawal case before anonymizing a creative record.".to_string(),
        ));
    }

    let prev_user_id = row.user_id;
    let anonymized_at: DateTime<Utc> = sqlx::query_scalar(
        r#"
        UPDATE creative_records
        SET display_name = 'Withdrawn Creative (Anonymized)',
            legal_name = 'Anonymized',
            practice = 'Anonymized',
            skills = '[]'::jsonb,
            interests = '[]'::jsonb,
            followup_channel = NULL,
            followup_coordinator_id = NULL,
            evidence_items = '[]'::jsonb,
            internal_notes = '',
            opted_in = false,
            public_review_state = 'not_submitted',
            approved_public_fingerprint = NULL,
            account_state = 'none',
            user_id = NULL,
            anonymized_at = now(),
            updated_at = now()
        WHERE id = $1
        RETURNING anonymized_at
        "#,
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE cases
        SET state = 'resolved',
            resolution_note = COALESCE(resolution_note, $1),
            resolved_by_user_id = COALESCE(resolved_by_user_id, $2),
            resolved_at = COALESCE(resolved_at, now()),
            updated_at = now()
        WHERE creative_record_id = $3
          AND kind = 'withdrawal'
          AND state = 'open'
        "#,
    )
    .bind(reason)
    .bind(session.user.id)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    let upload_keys: Vec<String> = sqlx::query_scalar(
        r#"
        UPDATE evidence_uploads
        SET taken_down_at = now(),
            takedown_reason = $1,
            taken_down_by_user_id = $2
        WHERE taken_down_at IS NULL
          AND (
            creative_record_id = $3
            OR ($4::uuid IS NOT NULL AND owner_user_id = $4)
          )
        RETURNING object_key
        "#,
    )
    .bind(reason)
    .bind(session.user.id)
    .bind(id)
    .bind(prev_user_id)
    .fetch_all(&mut *tx)
    .await?;

    let mut sessions_revoked = 0i64;
    if let Some(uid) = prev_user_id {
        let user_role: Option<String> =
            sqlx::query_scalar("SELECT role FROM users WHERE id = $1 FOR UPDATE")
                .bind(uid)
                .fetch_optional(&mut *tx)
                .await?;
        if user_role.as_deref() == Some("creative") {
            let rev_res = sqlx::query(
                r#"
                UPDATE sessions
                SET revoked_at = now()
                WHERE user_id = $1
                  AND revoked_at IS NULL
                "#,
            )
            .bind(uid)
            .execute(&mut *tx)
            .await?;
            sessions_revoked = i64::try_from(rev_res.rows_affected()).unwrap_or(0);

            sqlx::query(
                r#"
                UPDATE users
                SET email = NULL,
                    password_hash = NULL,
                    display_name = 'Withdrawn Creative (Anonymized)',
                    is_active = false,
                    updated_at = now()
                WHERE id = $1
                "#,
            )
            .bind(uid)
            .execute(&mut *tx)
            .await?;
        }
    }

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: id,
            action: "record_anonymized",
            from_state: Some(&row.app_state),
            to_state: Some("anonymized"),
            reason: Some(reason),
        },
    )
    .await?;

    tx.commit().await?;

    let uploads_deleted = i64::try_from(upload_keys.len()).unwrap_or(0);
    for key in upload_keys {
        if let Err(err) = state.storage.delete(&key).await {
            tracing::warn!(error = %err, object_key = %key, "best-effort upload delete failed");
        }
    }

    Ok(Json(AnonymizeRecordResponse {
        id,
        anonymized_at,
        reason: reason.to_string(),
        uploads_deleted,
        sessions_revoked,
    }))
}
