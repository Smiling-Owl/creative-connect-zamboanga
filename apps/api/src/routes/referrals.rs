use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::{is_unique_violation, AuthenticatedSession};
use crate::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use crate::domain::policy::{can, Action, Role, Target};
use crate::domain::records::is_listed;
use crate::error::ApiError;
use crate::jobs::enqueue_user_email_notification;
use crate::routes::opportunities::{
    count_used_places_tx, load_council_opportunity, CouncilOpportunityDto,
};
use crate::routes::records::{CaseDto, CaseRow};
use crate::routes::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/referrals/me", get(list_my_referrals))
        .route(
            "/api/v1/opportunities/{id}/interest",
            post(express_interest),
        )
        .route("/api/v1/referrals/{id}/respond", post(respond_referral))
        .route("/api/v1/referrals/{id}/withdraw", post(withdraw_referral))
        .route(
            "/api/v1/referrals/{id}/outcome-correction",
            post(request_outcome_correction),
        )
        .route(
            "/api/v1/council/opportunities/{id}/referrals",
            get(list_opportunity_referrals),
        )
        .route(
            "/api/v1/council/opportunities/{id}/invite",
            post(invite_creative),
        )
        .route(
            "/api/v1/council/referrals/{id}/review",
            post(review_referral),
        )
        .route(
            "/api/v1/council/referrals/{id}/confirm",
            post(confirm_referral),
        )
        .route(
            "/api/v1/council/referrals/{id}/outcome",
            post(record_outcome),
        )
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReferralDto {
    pub id: Uuid,
    pub creative_record_id: Uuid,
    pub creative_display_name: String,
    pub creative_council_reference: Option<String>,
    pub opportunity_id: Uuid,
    pub opportunity_title: String,
    pub opportunity_state: String,
    pub origin: String,
    pub state: String,
    pub practical_instructions: Option<String>,
    pub status_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VerifiedCandidateDto {
    pub record_id: Uuid,
    pub council_reference: Option<String>,
    pub display_name: String,
    pub domain: String,
    pub subsector: String,
    pub practice: String,
    pub general_location: String,
    pub is_listed: bool,
    pub has_referral: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpportunityReferralsResponse {
    pub opportunity: CouncilOpportunityDto,
    pub referrals: Vec<ReferralDto>,
    pub candidates: Vec<VerifiedCandidateDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RespondReferralPayload {
    pub decision: String,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReferralReasonPayload {
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InviteCreativePayload {
    pub creative_record_id: Uuid,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReviewReferralPayload {
    pub decision: String,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmReferralPayload {
    pub practical_instructions: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecordOutcomePayload {
    pub outcome: String,
    pub reason: Option<String>,
}

#[derive(sqlx::FromRow)]
pub(crate) struct ReferralJoinRow {
    id: Uuid,
    creative_record_id: Uuid,
    creative_display_name: String,
    creative_council_reference: Option<String>,
    opportunity_id: Uuid,
    opportunity_title: String,
    opportunity_state: String,
    origin: String,
    state: String,
    practical_instructions: Option<String>,
    status_reason: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl ReferralJoinRow {
    pub(crate) fn into_dto(self) -> ReferralDto {
        ReferralDto {
            id: self.id,
            creative_record_id: self.creative_record_id,
            creative_display_name: self.creative_display_name,
            creative_council_reference: self.creative_council_reference,
            opportunity_id: self.opportunity_id,
            opportunity_title: self.opportunity_title,
            opportunity_state: self.opportunity_state,
            origin: self.origin,
            state: self.state,
            practical_instructions: self.practical_instructions,
            status_reason: self.status_reason,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct OppLockRow {
    state: String,
    capacity: i32,
    deadline_date: NaiveDate,
}

#[derive(sqlx::FromRow)]
struct ReferralLockRow {
    id: Uuid,
    creative_record_id: Uuid,
    opportunity_id: Uuid,
    state: String,
    owner_user_id: Option<Uuid>,
    intake_site_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct CandidateRow {
    record_id: Uuid,
    council_reference: Option<String>,
    display_name: String,
    domain: String,
    subsector: String,
    practice: String,
    general_location: String,
    app_state: String,
    opted_in: bool,
    public_review_state: String,
    duplicate_linked_to_id: Option<Uuid>,
    has_referral: bool,
}

pub(crate) const REFERRAL_SELECT: &str = r#"
    SELECT r.id,
           r.creative_record_id,
           cr.display_name AS creative_display_name,
           cr.council_reference AS creative_council_reference,
           r.opportunity_id,
           o.title AS opportunity_title,
           o.state AS opportunity_state,
           r.origin,
           r.state,
           r.practical_instructions,
           r.status_reason,
           r.created_at,
           r.updated_at
    FROM referrals r
    INNER JOIN creative_records cr ON cr.id = r.creative_record_id
    INNER JOIN opportunities o ON o.id = r.opportunity_id
"#;

async fn load_referral_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<ReferralDto, ApiError> {
    let sql = format!("{REFERRAL_SELECT} WHERE r.id = $1");
    let row = sqlx::query_as::<_, ReferralJoinRow>(&sql)
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
    Ok(row.into_dto())
}

async fn lock_referral_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<ReferralLockRow, ApiError> {
    sqlx::query_as::<_, ReferralLockRow>(
        r#"
        SELECT r.id,
               r.creative_record_id,
               r.opportunity_id,
               r.state,
               cr.user_id AS owner_user_id,
               cr.intake_site_id
        FROM referrals r
        INNER JOIN creative_records cr ON cr.id = r.creative_record_id
        WHERE r.id = $1
        FOR UPDATE OF r
        "#,
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(ApiError::NotFound)
}

async fn lock_open_published_opportunity(
    tx: &mut Transaction<'_, Postgres>,
    opportunity_id: Uuid,
    check_deadline: bool,
) -> Result<(), ApiError> {
    let opp = sqlx::query_as::<_, OppLockRow>(
        "SELECT state, capacity, deadline_date FROM opportunities WHERE id = $1 FOR UPDATE",
    )
    .bind(opportunity_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(ApiError::NotFound)?;

    if opp.state != "published" {
        return Err(ApiError::Conflict(
            "This opportunity is not open for referrals.".to_string(),
        ));
    }
    if check_deadline && opp.deadline_date < Utc::now().date_naive() {
        return Err(ApiError::Conflict(
            "The deadline for this opportunity has passed.".to_string(),
        ));
    }
    let used = count_used_places_tx(tx, opportunity_id).await?;
    if used >= i64::from(opp.capacity) {
        return Err(ApiError::Conflict(
            "All places for this opportunity are already full.".to_string(),
        ));
    }
    Ok(())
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

#[utoipa::path(
    get,
    path = "/api/v1/referrals/me",
    responses(
        (status = 200, description = "Creative's own referrals", body = [ReferralDto]),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Creative role required", body = crate::error::ErrorBody)
    )
)]
pub async fn list_my_referrals(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<Vec<ReferralDto>>, ApiError> {
    if session.user.role != Role::Creative {
        return Err(ApiError::Forbidden);
    }

    let sql = format!("{REFERRAL_SELECT} WHERE cr.user_id = $1 ORDER BY r.updated_at DESC");
    let rows = sqlx::query_as::<_, ReferralJoinRow>(&sql)
        .bind(session.user.id)
        .fetch_all(&state.pool)
        .await?;

    let items = rows.into_iter().map(ReferralJoinRow::into_dto).collect();
    Ok(Json(items))
}

#[utoipa::path(
    post,
    path = "/api/v1/opportunities/{id}/interest",
    params(
        ("id" = Uuid, Path, description = "Opportunity ID")
    ),
    responses(
        (status = 201, description = "Interest recorded", body = ReferralDto),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Creative role required", body = crate::error::ErrorBody),
        (status = 404, description = "Opportunity not found", body = crate::error::ErrorBody),
        (status = 409, description = "Unverified record, full/closed/expired opportunity, or duplicate referral", body = crate::error::ErrorBody)
    )
)]
pub async fn express_interest(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(opportunity_id): Path<Uuid>,
) -> Result<(StatusCode, Json<ReferralDto>), ApiError> {
    if session.user.role != Role::Creative {
        return Err(ApiError::Forbidden);
    }

    let mut tx = state.pool.begin().await?;
    lock_open_published_opportunity(&mut tx, opportunity_id, true).await?;

    let record: Option<(Uuid, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, app_state, duplicate_linked_to_id FROM creative_records WHERE user_id = $1",
    )
    .bind(session.user.id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((record_id, app_state, linked_to)) = record else {
        return Err(ApiError::Conflict(
            "Complete and verify your creative record before expressing interest.".to_string(),
        ));
    };
    if app_state != "verified" || linked_to.is_some() {
        return Err(ApiError::Conflict(
            "Your creative record must be verified before expressing interest.".to_string(),
        ));
    }

    let referral_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO referrals (creative_record_id, opportunity_id, origin, state)
        VALUES ($1, $2, 'interest', 'interest')
        RETURNING id
        "#,
    )
    .bind(record_id)
    .bind(opportunity_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            ApiError::Conflict(
                "You already have a referral record for this opportunity.".to_string(),
            )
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
            entity_type: AuditEntityType::Referral,
            entity_id: referral_id,
            action: "referral_interest_expressed",
            from_state: None,
            to_state: Some("interest"),
            reason: None,
        },
    )
    .await?;

    let dto = load_referral_tx(&mut tx, referral_id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dto)))
}

#[utoipa::path(
    post,
    path = "/api/v1/referrals/{id}/respond",
    params(
        ("id" = Uuid, Path, description = "Referral ID")
    ),
    request_body = RespondReferralPayload,
    responses(
        (status = 200, description = "Offer response recorded", body = ReferralDto),
        (status = 400, description = "Invalid decision", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Not permitted to respond to this referral", body = crate::error::ErrorBody),
        (status = 404, description = "Referral not found", body = crate::error::ErrorBody),
        (status = 409, description = "Referral is not in offered state", body = crate::error::ErrorBody)
    )
)]
pub async fn respond_referral(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<RespondReferralPayload>,
) -> Result<Json<ReferralDto>, ApiError> {
    if !matches!(session.user.role, Role::Creative | Role::Coordinator) {
        return Err(ApiError::Forbidden);
    }

    let (next_state, action) = match req.decision.trim() {
        "accept" => ("accepted", "referral_accepted"),
        "decline" => ("declined", "referral_declined"),
        _ => {
            return Err(ApiError::BadRequest(
                "Decision must be accept or decline.".to_string(),
            ));
        }
    };
    let reason = clean_opt(req.reason.as_deref());

    let mut tx = state.pool.begin().await?;
    let row = lock_referral_tx(&mut tx, id).await?;

    let allowed = can(
        &session.actor(),
        Action::RespondReferral,
        &Target {
            owner_user_id: row.owner_user_id,
            site_id: row.intake_site_id,
        },
    );
    if !allowed {
        return Err(ApiError::Forbidden);
    }

    if row.state != "offered" {
        return Err(ApiError::Conflict(
            "Only offered referrals can be accepted or declined.".to_string(),
        ));
    }

    sqlx::query(
        r#"
        UPDATE referrals
        SET state = $1,
            status_reason = COALESCE($2, status_reason),
            updated_at = now()
        WHERE id = $3
        "#,
    )
    .bind(next_state)
    .bind(reason)
    .bind(id)
    .execute(&mut *tx)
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
            entity_type: AuditEntityType::Referral,
            entity_id: id,
            action,
            from_state: Some("offered"),
            to_state: Some(next_state),
            reason,
        },
    )
    .await?;

    let dto = load_referral_tx(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(dto))
}

#[utoipa::path(
    post,
    path = "/api/v1/referrals/{id}/withdraw",
    params(
        ("id" = Uuid, Path, description = "Referral ID")
    ),
    request_body = ReferralReasonPayload,
    responses(
        (status = 200, description = "Referral withdrawn", body = ReferralDto),
        (status = 400, description = "Reason is required", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Not permitted to withdraw this referral", body = crate::error::ErrorBody),
        (status = 404, description = "Referral not found", body = crate::error::ErrorBody),
        (status = 409, description = "Referral cannot be withdrawn in its current state", body = crate::error::ErrorBody)
    )
)]
pub async fn withdraw_referral(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ReferralReasonPayload>,
) -> Result<Json<ReferralDto>, ApiError> {
    if !matches!(session.user.role, Role::Creative | Role::Coordinator) {
        return Err(ApiError::Forbidden);
    }

    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(ApiError::BadRequest(
            "Provide a reason before withdrawing.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let row = lock_referral_tx(&mut tx, id).await?;

    let allowed = can(
        &session.actor(),
        Action::RespondReferral,
        &Target {
            owner_user_id: row.owner_user_id,
            site_id: row.intake_site_id,
        },
    );
    if !allowed {
        return Err(ApiError::Forbidden);
    }

    if !matches!(
        row.state.as_str(),
        "interest" | "under_review" | "offered" | "accepted" | "confirmed"
    ) {
        return Err(ApiError::Conflict(
            "This referral can no longer be withdrawn.".to_string(),
        ));
    }

    sqlx::query(
        r#"
        UPDATE referrals
        SET state = 'cancelled',
            status_reason = $1,
            updated_at = now()
        WHERE id = $2
        "#,
    )
    .bind(reason)
    .bind(id)
    .execute(&mut *tx)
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
            entity_type: AuditEntityType::Referral,
            entity_id: id,
            action: "referral_withdrawn",
            from_state: Some(&row.state),
            to_state: Some("cancelled"),
            reason: Some(reason),
        },
    )
    .await?;

    let dto = load_referral_tx(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(dto))
}

#[utoipa::path(
    post,
    path = "/api/v1/referrals/{id}/outcome-correction",
    params(
        ("id" = Uuid, Path, description = "Referral ID")
    ),
    request_body = ReferralReasonPayload,
    responses(
        (status = 201, description = "Outcome correction case opened", body = CaseDto),
        (status = 400, description = "Reason is required", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Not permitted to request outcome correction", body = crate::error::ErrorBody),
        (status = 404, description = "Referral not found", body = crate::error::ErrorBody),
        (status = 409, description = "Referral has no recorded outcome yet", body = crate::error::ErrorBody)
    )
)]
pub async fn request_outcome_correction(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ReferralReasonPayload>,
) -> Result<(StatusCode, Json<CaseDto>), ApiError> {
    if !matches!(session.user.role, Role::Creative | Role::Coordinator) {
        return Err(ApiError::Forbidden);
    }

    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(ApiError::BadRequest(
            "Provide a reason for the outcome correction request.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let row = lock_referral_tx(&mut tx, id).await?;

    let allowed = can(
        &session.actor(),
        Action::RequestCase,
        &Target {
            owner_user_id: row.owner_user_id,
            site_id: row.intake_site_id,
        },
    );
    if !allowed {
        return Err(ApiError::Forbidden);
    }

    if !matches!(
        row.state.as_str(),
        "completed" | "did_not_attend" | "awaiting_follow_up"
    ) {
        return Err(ApiError::Conflict(
            "Outcome corrections are only available after an outcome is recorded.".to_string(),
        ));
    }

    let via_coordinator_id = if session.user.role == Role::Coordinator {
        Some(session.user.id)
    } else {
        None
    };

    let case_row = sqlx::query_as::<_, CaseRow>(
        r#"
        INSERT INTO cases (
            creative_record_id, referral_id, kind, state,
            requested_by_user_id, via_coordinator_id, reason
        )
        VALUES ($1, $2, 'outcome_correction', 'open', $3, $4, $5)
        RETURNING id, creative_record_id, referral_id, kind, state, reason,
                  resolution_note, resolved_at, created_at, updated_at
        "#,
    )
    .bind(row.creative_record_id)
    .bind(row.id)
    .bind(session.user.id)
    .bind(via_coordinator_id)
    .bind(reason)
    .fetch_one(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id,
            entity_type: AuditEntityType::Referral,
            entity_id: row.id,
            action: "outcome_correction_requested",
            from_state: Some(&row.state),
            to_state: Some("open"),
            reason: Some(reason),
        },
    )
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(case_row.into_dto())))
}

#[utoipa::path(
    get,
    path = "/api/v1/council/opportunities/{id}/referrals",
    params(
        ("id" = Uuid, Path, description = "Opportunity ID")
    ),
    responses(
        (status = 200, description = "Opportunity referral tracker with verified candidates", body = OpportunityReferralsResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Opportunity not found", body = crate::error::ErrorBody)
    )
)]
pub async fn list_opportunity_referrals(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(opportunity_id): Path<Uuid>,
) -> Result<Json<OpportunityReferralsResponse>, ApiError> {
    require_council(&session)?;

    let opportunity = load_council_opportunity(&state.pool, opportunity_id).await?;

    let referrals_sql =
        format!("{REFERRAL_SELECT} WHERE r.opportunity_id = $1 ORDER BY r.updated_at DESC");
    let referral_rows = sqlx::query_as::<_, ReferralJoinRow>(&referrals_sql)
        .bind(opportunity_id)
        .fetch_all(&state.pool)
        .await?;

    let candidate_rows = sqlx::query_as::<_, CandidateRow>(
        r#"
        SELECT cr.id AS record_id,
               cr.council_reference,
               cr.display_name,
               cr.domain,
               cr.subsector,
               cr.practice,
               cr.general_location,
               cr.app_state,
               cr.opted_in,
               cr.public_review_state,
               cr.duplicate_linked_to_id,
               EXISTS(
                   SELECT 1
                   FROM referrals r
                   WHERE r.creative_record_id = cr.id
                     AND r.opportunity_id = $1
               ) AS has_referral
        FROM creative_records cr
        WHERE cr.app_state = 'verified'
          AND cr.duplicate_linked_to_id IS NULL
        ORDER BY cr.display_name ASC
        LIMIT 200
        "#,
    )
    .bind(opportunity_id)
    .fetch_all(&state.pool)
    .await?;

    let candidates = candidate_rows
        .into_iter()
        .map(|row| {
            let listed = is_listed(
                &row.app_state,
                row.opted_in,
                &row.public_review_state,
                row.duplicate_linked_to_id,
            );
            VerifiedCandidateDto {
                record_id: row.record_id,
                council_reference: row.council_reference,
                display_name: row.display_name,
                domain: row.domain,
                subsector: row.subsector,
                practice: row.practice,
                general_location: row.general_location,
                is_listed: listed,
                has_referral: row.has_referral,
            }
        })
        .collect();

    Ok(Json(OpportunityReferralsResponse {
        opportunity,
        referrals: referral_rows
            .into_iter()
            .map(ReferralJoinRow::into_dto)
            .collect(),
        candidates,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/opportunities/{id}/invite",
    params(
        ("id" = Uuid, Path, description = "Opportunity ID")
    ),
    request_body = InviteCreativePayload,
    responses(
        (status = 201, description = "Verified creative invited to opportunity", body = ReferralDto),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Opportunity or creative record not found", body = crate::error::ErrorBody),
        (status = 409, description = "Opportunity full/closed/expired, unverified/alias record, or duplicate referral", body = crate::error::ErrorBody)
    )
)]
pub async fn invite_creative(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(opportunity_id): Path<Uuid>,
    Json(req): Json<InviteCreativePayload>,
) -> Result<(StatusCode, Json<ReferralDto>), ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    lock_open_published_opportunity(&mut tx, opportunity_id, true).await?;

    let record: Option<(Option<Uuid>, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT user_id, app_state, duplicate_linked_to_id FROM creative_records WHERE id = $1",
    )
    .bind(req.creative_record_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((owner_user_id, app_state, linked_to)) = record else {
        return Err(ApiError::NotFound);
    };
    if app_state != "verified" || linked_to.is_some() {
        return Err(ApiError::Conflict(
            "Only verified, non-alias creative records can be invited.".to_string(),
        ));
    }

    let referral_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO referrals (creative_record_id, opportunity_id, origin, state)
        VALUES ($1, $2, 'invitation', 'offered')
        RETURNING id
        "#,
    )
    .bind(req.creative_record_id)
    .bind(opportunity_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            ApiError::Conflict(
                "A referral already exists for this creative and opportunity.".to_string(),
            )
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
            entity_type: AuditEntityType::Referral,
            entity_id: referral_id,
            action: "referral_invited",
            from_state: None,
            to_state: Some("offered"),
            reason: None,
        },
    )
    .await?;

    enqueue_user_email_notification(
        &mut tx,
        owner_user_id,
        "JUNTO: You have a new opportunity invitation",
        "The council invited you to an opportunity. Sign in to JUNTO to review details and respond.",
    )
    .await?;

    let dto = load_referral_tx(&mut tx, referral_id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dto)))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/referrals/{id}/review",
    params(
        ("id" = Uuid, Path, description = "Referral ID")
    ),
    request_body = ReviewReferralPayload,
    responses(
        (status = 200, description = "Referral review decision recorded", body = ReferralDto),
        (status = 400, description = "Invalid decision or missing reason", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Referral not found", body = crate::error::ErrorBody),
        (status = 409, description = "Invalid state transition or opportunity full/closed", body = crate::error::ErrorBody)
    )
)]
pub async fn review_referral(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ReviewReferralPayload>,
) -> Result<Json<ReferralDto>, ApiError> {
    require_council(&session)?;

    let decision = req.decision.trim();
    let reason = clean_opt(req.reason.as_deref());

    let mut tx = state.pool.begin().await?;
    let row = lock_referral_tx(&mut tx, id).await?;

    let (next_state, action, recorded_reason) = match decision {
        "under_review" => {
            if row.state != "interest" {
                return Err(ApiError::Conflict(
                    "Only new interest referrals can move to under_review.".to_string(),
                ));
            }
            ("under_review", "referral_review_started", None)
        }
        "offer" => {
            if !matches!(row.state.as_str(), "interest" | "under_review") {
                return Err(ApiError::Conflict(
                    "Only interest or under-review referrals can be offered a place.".to_string(),
                ));
            }
            lock_open_published_opportunity(&mut tx, row.opportunity_id, true).await?;
            ("offered", "referral_offered", reason)
        }
        "not_selected" => {
            if !matches!(row.state.as_str(), "interest" | "under_review") {
                return Err(ApiError::Conflict(
                    "Only interest or under-review referrals can be marked not selected."
                        .to_string(),
                ));
            }
            let Some(r) = reason else {
                return Err(ApiError::BadRequest(
                    "Provide a reason when marking a referral not selected.".to_string(),
                ));
            };
            ("not_selected", "referral_not_selected", Some(r))
        }
        _ => {
            return Err(ApiError::BadRequest(
                "Decision must be under_review, offer, or not_selected.".to_string(),
            ));
        }
    };

    sqlx::query(
        r#"
        UPDATE referrals
        SET state = $1,
            status_reason = COALESCE($2, status_reason),
            updated_at = now()
        WHERE id = $3
        "#,
    )
    .bind(next_state)
    .bind(recorded_reason)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Referral,
            entity_id: id,
            action,
            from_state: Some(&row.state),
            to_state: Some(next_state),
            reason: recorded_reason,
        },
    )
    .await?;

    let dto = load_referral_tx(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(dto))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/referrals/{id}/confirm",
    params(
        ("id" = Uuid, Path, description = "Referral ID")
    ),
    request_body = ConfirmReferralPayload,
    responses(
        (status = 200, description = "Referral place confirmed with practical instructions", body = ReferralDto),
        (status = 400, description = "Practical instructions are required", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Referral not found", body = crate::error::ErrorBody),
        (status = 409, description = "Referral not accepted or opportunity full/not published", body = crate::error::ErrorBody)
    )
)]
pub async fn confirm_referral(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<ConfirmReferralPayload>,
) -> Result<Json<ReferralDto>, ApiError> {
    require_council(&session)?;

    let instructions = req.practical_instructions.trim();
    if instructions.is_empty() {
        return Err(ApiError::BadRequest(
            "Provide practical instructions before confirming a place.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let row = lock_referral_tx(&mut tx, id).await?;

    if row.state != "accepted" {
        return Err(ApiError::Conflict(
            "Only accepted referrals can be confirmed.".to_string(),
        ));
    }

    lock_open_published_opportunity(&mut tx, row.opportunity_id, false).await?;

    sqlx::query(
        r#"
        UPDATE referrals
        SET state = 'confirmed',
            practical_instructions = $1,
            updated_at = now()
        WHERE id = $2
        "#,
    )
    .bind(instructions)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Referral,
            entity_id: id,
            action: "referral_confirmed",
            from_state: Some("accepted"),
            to_state: Some("confirmed"),
            reason: None,
        },
    )
    .await?;

    enqueue_user_email_notification(
        &mut tx,
        row.owner_user_id,
        "JUNTO: Your opportunity place is confirmed",
        "The council confirmed your place and added practical instructions. Sign in to JUNTO to review them.",
    )
    .await?;

    let dto = load_referral_tx(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(dto))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/referrals/{id}/outcome",
    params(
        ("id" = Uuid, Path, description = "Referral ID")
    ),
    request_body = RecordOutcomePayload,
    responses(
        (status = 200, description = "Referral outcome recorded or corrected", body = ReferralDto),
        (status = 400, description = "Invalid outcome or missing correction reason", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Referral not found", body = crate::error::ErrorBody),
        (status = 409, description = "Referral must be confirmed before recording an outcome", body = crate::error::ErrorBody)
    )
)]
pub async fn record_outcome(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<RecordOutcomePayload>,
) -> Result<Json<ReferralDto>, ApiError> {
    require_council(&session)?;

    let outcome = req.outcome.trim();
    if !matches!(
        outcome,
        "completed" | "did_not_attend" | "awaiting_follow_up"
    ) {
        return Err(ApiError::BadRequest(
            "Outcome must be completed, did_not_attend, or awaiting_follow_up.".to_string(),
        ));
    }
    let reason = clean_opt(req.reason.as_deref());

    let mut tx = state.pool.begin().await?;
    let row = lock_referral_tx(&mut tx, id).await?;

    if !matches!(
        row.state.as_str(),
        "confirmed" | "awaiting_follow_up" | "completed" | "did_not_attend"
    ) {
        return Err(ApiError::Conflict(
            "Confirm the referral place before recording an outcome.".to_string(),
        ));
    }

    let is_correction = matches!(row.state.as_str(), "completed" | "did_not_attend");
    if is_correction && reason.is_none() {
        return Err(ApiError::BadRequest(
            "Provide a reason when correcting a recorded outcome.".to_string(),
        ));
    }

    sqlx::query(
        r#"
        UPDATE referrals
        SET state = $1,
            status_reason = COALESCE($2, status_reason),
            updated_at = now()
        WHERE id = $3
        "#,
    )
    .bind(outcome)
    .bind(reason)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    let action = if is_correction {
        "outcome_corrected"
    } else {
        "outcome_recorded"
    };

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Referral,
            entity_id: id,
            action,
            from_state: Some(&row.state),
            to_state: Some(outcome),
            reason,
        },
    )
    .await?;

    let dto = load_referral_tx(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(dto))
}
