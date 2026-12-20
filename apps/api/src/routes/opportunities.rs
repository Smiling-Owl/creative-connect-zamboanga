use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::AuthenticatedSession;
use crate::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use crate::domain::policy::Role;
use crate::error::ApiError;
use crate::jobs::enqueue_user_email_notification;
use crate::routes::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/council/opportunities",
            get(list_opportunities).post(create_opportunity),
        )
        .route(
            "/api/v1/council/opportunities/{id}",
            get(get_opportunity).patch(update_opportunity),
        )
        .route(
            "/api/v1/council/opportunities/{id}/publish",
            post(publish_opportunity),
        )
        .route(
            "/api/v1/council/opportunities/{id}/close",
            post(close_opportunity),
        )
        .route(
            "/api/v1/council/opportunities/{id}/cancel",
            post(cancel_opportunity),
        )
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CouncilOpportunityDto {
    pub id: Uuid,
    pub title: String,
    pub kind: String,
    pub provider_name: String,
    pub description: String,
    pub eligibility: String,
    pub cost: String,
    pub capacity: i32,
    pub used_places: i64,
    pub remaining_places: i64,
    pub deadline_date: NaiveDate,
    pub delivery_location: String,
    pub owner_name: String,
    pub next_step: String,
    pub contact_route: String,
    pub state: String,
    pub cancel_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpportunityPayload {
    pub title: String,
    pub kind: String,
    pub provider_name: String,
    pub description: String,
    pub eligibility: String,
    pub cost: String,
    pub capacity: i32,
    pub deadline_date: NaiveDate,
    pub delivery_location: String,
    pub owner_name: String,
    pub next_step: String,
    pub contact_route: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CancelOpportunityPayload {
    pub reason: String,
}

#[derive(sqlx::FromRow)]
pub(crate) struct CouncilOpportunityRow {
    pub(crate) id: Uuid,
    pub(crate) title: String,
    pub(crate) kind: String,
    pub(crate) provider_name: String,
    pub(crate) description: String,
    pub(crate) eligibility: String,
    pub(crate) cost: String,
    pub(crate) capacity: i32,
    pub(crate) deadline_date: NaiveDate,
    pub(crate) delivery_location: String,
    pub(crate) owner_name: String,
    pub(crate) next_step: String,
    pub(crate) contact_route: String,
    pub(crate) state: String,
    pub(crate) cancel_reason: Option<String>,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct CouncilOpportunityWithUsedRow {
    #[sqlx(flatten)]
    opp: CouncilOpportunityRow,
    used_places: i64,
}

impl CouncilOpportunityRow {
    pub(crate) fn into_dto(self, used_places: i64) -> CouncilOpportunityDto {
        let remaining_places = (i64::from(self.capacity) - used_places).max(0);
        CouncilOpportunityDto {
            id: self.id,
            title: self.title,
            kind: self.kind,
            provider_name: self.provider_name,
            description: self.description,
            eligibility: self.eligibility,
            cost: self.cost,
            capacity: self.capacity,
            used_places,
            remaining_places,
            deadline_date: self.deadline_date,
            delivery_location: self.delivery_location,
            owner_name: self.owner_name,
            next_step: self.next_step,
            contact_route: self.contact_route,
            state: self.state,
            cancel_reason: self.cancel_reason,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

const OPP_COLUMNS: &str = r#"
    id, title, kind, provider_name, description, eligibility, cost,
    capacity, deadline_date, delivery_location, owner_name, next_step,
    contact_route, state, cancel_reason, created_at, updated_at
"#;

fn require_council(session: &AuthenticatedSession) -> Result<(), ApiError> {
    if session.user.role != Role::Council {
        return Err(ApiError::Forbidden);
    }
    Ok(())
}

fn require_non_empty<'a>(value: &'a str, label: &str) -> Result<&'a str, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ApiError::BadRequest(format!("{label} is required.")));
    }
    Ok(trimmed)
}

pub(crate) async fn count_used_places_tx(
    tx: &mut Transaction<'_, Postgres>,
    opportunity_id: Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar::<_, i64>(
        r#"
        SELECT count(*)::bigint
        FROM referrals
        WHERE opportunity_id = $1
          AND state IN ('confirmed', 'completed', 'did_not_attend', 'awaiting_follow_up')
        "#,
    )
    .bind(opportunity_id)
    .fetch_one(&mut **tx)
    .await
}

pub(crate) async fn load_council_opportunity(
    pool: &PgPool,
    id: Uuid,
) -> Result<CouncilOpportunityDto, ApiError> {
    let sql = format!(
        r#"
        WITH used AS (
            SELECT opportunity_id, count(*)::bigint AS used_places
            FROM referrals
            WHERE state IN ('confirmed', 'completed', 'did_not_attend', 'awaiting_follow_up')
            GROUP BY opportunity_id
        )
        SELECT {OPP_COLUMNS},
               COALESCE(used.used_places, 0) AS used_places
        FROM opportunities
        LEFT JOIN used ON used.opportunity_id = opportunities.id
        WHERE opportunities.id = $1
        "#
    );
    let row = sqlx::query_as::<_, CouncilOpportunityWithUsedRow>(&sql)
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(ApiError::NotFound)?;

    Ok(row.opp.into_dto(row.used_places))
}

#[utoipa::path(
    get,
    path = "/api/v1/council/opportunities",
    responses(
        (status = 200, description = "All council opportunities with capacity usage", body = [CouncilOpportunityDto]),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn list_opportunities(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<Vec<CouncilOpportunityDto>>, ApiError> {
    require_council(&session)?;

    let sql = format!(
        r#"
        WITH used AS (
            SELECT opportunity_id, count(*)::bigint AS used_places
            FROM referrals
            WHERE state IN ('confirmed', 'completed', 'did_not_attend', 'awaiting_follow_up')
            GROUP BY opportunity_id
        )
        SELECT {OPP_COLUMNS},
               COALESCE(used.used_places, 0) AS used_places
        FROM opportunities
        LEFT JOIN used ON used.opportunity_id = opportunities.id
        ORDER BY deadline_date ASC, created_at DESC
        LIMIT 200
        "#
    );

    let rows = sqlx::query_as::<_, CouncilOpportunityWithUsedRow>(&sql)
        .fetch_all(&state.pool)
        .await?;

    let items = rows
        .into_iter()
        .map(|row| row.opp.into_dto(row.used_places))
        .collect();
    Ok(Json(items))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/opportunities",
    request_body = OpportunityPayload,
    responses(
        (status = 201, description = "Draft opportunity created", body = CouncilOpportunityDto),
        (status = 400, description = "Validation error", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn create_opportunity(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<OpportunityPayload>,
) -> Result<(StatusCode, Json<CouncilOpportunityDto>), ApiError> {
    require_council(&session)?;

    let title = require_non_empty(&req.title, "Title")?;
    let kind = require_non_empty(&req.kind, "Opportunity type")?;
    let provider_name = require_non_empty(&req.provider_name, "Provider name")?;
    let description = require_non_empty(&req.description, "Description")?;
    let eligibility = require_non_empty(&req.eligibility, "Eligibility")?;
    let cost = require_non_empty(&req.cost, "Cost")?;
    let delivery_location = require_non_empty(&req.delivery_location, "Delivery location")?;
    let owner_name = require_non_empty(&req.owner_name, "Responsible owner")?;
    let next_step = require_non_empty(&req.next_step, "Next step")?;
    let contact_route = require_non_empty(&req.contact_route, "Contact route")?;
    if req.capacity < 1 {
        return Err(ApiError::BadRequest(
            "Capacity must be at least 1 place.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let insert_sql = format!(
        r#"
        INSERT INTO opportunities (
            title, kind, provider_name, description, eligibility, cost,
            capacity, deadline_date, delivery_location, owner_name,
            next_step, contact_route, state, created_by_user_id
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, 'draft', $13)
        RETURNING {OPP_COLUMNS}
        "#
    );

    let row = sqlx::query_as::<_, CouncilOpportunityRow>(&insert_sql)
        .bind(title)
        .bind(kind)
        .bind(provider_name)
        .bind(description)
        .bind(eligibility)
        .bind(cost)
        .bind(req.capacity)
        .bind(req.deadline_date)
        .bind(delivery_location)
        .bind(owner_name)
        .bind(next_step)
        .bind(contact_route)
        .bind(session.user.id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Opportunity,
            entity_id: row.id,
            action: "opportunity_created",
            from_state: None,
            to_state: Some("draft"),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row.into_dto(0))))
}

#[utoipa::path(
    get,
    path = "/api/v1/council/opportunities/{id}",
    params(
        ("id" = Uuid, Path, description = "Opportunity ID")
    ),
    responses(
        (status = 200, description = "Council opportunity detail", body = CouncilOpportunityDto),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Opportunity not found", body = crate::error::ErrorBody)
    )
)]
pub async fn get_opportunity(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
) -> Result<Json<CouncilOpportunityDto>, ApiError> {
    require_council(&session)?;
    let dto = load_council_opportunity(&state.pool, id).await?;
    Ok(Json(dto))
}

#[utoipa::path(
    patch,
    path = "/api/v1/council/opportunities/{id}",
    params(
        ("id" = Uuid, Path, description = "Opportunity ID")
    ),
    request_body = OpportunityPayload,
    responses(
        (status = 200, description = "Opportunity updated", body = CouncilOpportunityDto),
        (status = 400, description = "Validation error", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Opportunity not found", body = crate::error::ErrorBody),
        (status = 409, description = "Cancelled opportunity or capacity below used places", body = crate::error::ErrorBody)
    )
)]
pub async fn update_opportunity(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<OpportunityPayload>,
) -> Result<Json<CouncilOpportunityDto>, ApiError> {
    require_council(&session)?;

    let title = require_non_empty(&req.title, "Title")?;
    let kind = require_non_empty(&req.kind, "Opportunity type")?;
    let provider_name = require_non_empty(&req.provider_name, "Provider name")?;
    let description = require_non_empty(&req.description, "Description")?;
    let eligibility = require_non_empty(&req.eligibility, "Eligibility")?;
    let cost = require_non_empty(&req.cost, "Cost")?;
    let delivery_location = require_non_empty(&req.delivery_location, "Delivery location")?;
    let owner_name = require_non_empty(&req.owner_name, "Responsible owner")?;
    let next_step = require_non_empty(&req.next_step, "Next step")?;
    let contact_route = require_non_empty(&req.contact_route, "Contact route")?;
    if req.capacity < 1 {
        return Err(ApiError::BadRequest(
            "Capacity must be at least 1 place.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let lock_sql = format!("SELECT {OPP_COLUMNS} FROM opportunities WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilOpportunityRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if row.state == "cancelled" {
        return Err(ApiError::Conflict(
            "Cancelled opportunities cannot be edited.".to_string(),
        ));
    }

    let used_places = count_used_places_tx(&mut tx, id).await?;
    if i64::from(req.capacity) < used_places {
        return Err(ApiError::Conflict(
            "Capacity cannot be reduced below the number of confirmed or completed places."
                .to_string(),
        ));
    }

    let material_change = row.state == "published"
        && (req.deadline_date != row.deadline_date
            || delivery_location != row.delivery_location
            || cost != row.cost);

    let update_sql = format!(
        r#"
        UPDATE opportunities
        SET title = $1,
            kind = $2,
            provider_name = $3,
            description = $4,
            eligibility = $5,
            cost = $6,
            capacity = $7,
            deadline_date = $8,
            delivery_location = $9,
            owner_name = $10,
            next_step = $11,
            contact_route = $12,
            updated_at = now()
        WHERE id = $13
        RETURNING {OPP_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilOpportunityRow>(&update_sql)
        .bind(title)
        .bind(kind)
        .bind(provider_name)
        .bind(description)
        .bind(eligibility)
        .bind(cost)
        .bind(req.capacity)
        .bind(req.deadline_date)
        .bind(delivery_location)
        .bind(owner_name)
        .bind(next_step)
        .bind(contact_route)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    if material_change {
        let reverted_ids: Vec<Uuid> = sqlx::query_scalar(
            r#"
            UPDATE referrals
            SET state = 'accepted',
                updated_at = now()
            WHERE opportunity_id = $1
              AND state = 'confirmed'
            RETURNING id
            "#,
        )
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;

        for referral_id in reverted_ids {
            append_audit_event(
                &mut tx,
                AuditEventInput {
                    actor_id: Some(session.user.id),
                    actor_role: session.user.role.as_str(),
                    via_coordinator_id: None,
                    entity_type: AuditEntityType::Referral,
                    entity_id: referral_id,
                    action: "referral_reconfirmation_required",
                    from_state: Some("confirmed"),
                    to_state: Some("accepted"),
                    reason: Some("Material opportunity details changed."),
                },
            )
            .await?;
        }
    }

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Opportunity,
            entity_id: id,
            action: "opportunity_updated",
            from_state: Some(&row.state),
            to_state: Some(&updated.state),
            reason: None,
        },
    )
    .await?;

    let final_used = count_used_places_tx(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(updated.into_dto(final_used)))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/opportunities/{id}/publish",
    params(
        ("id" = Uuid, Path, description = "Opportunity ID")
    ),
    responses(
        (status = 200, description = "Opportunity published", body = CouncilOpportunityDto),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Opportunity not found", body = crate::error::ErrorBody),
        (status = 409, description = "Only draft opportunities can be published", body = crate::error::ErrorBody)
    )
)]
pub async fn publish_opportunity(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
) -> Result<Json<CouncilOpportunityDto>, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let lock_sql = format!("SELECT {OPP_COLUMNS} FROM opportunities WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilOpportunityRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if row.state != "draft" {
        return Err(ApiError::Conflict(
            "Only draft opportunities can be published.".to_string(),
        ));
    }

    let update_sql = format!(
        r#"
        UPDATE opportunities
        SET state = 'published',
            updated_at = now()
        WHERE id = $1
        RETURNING {OPP_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilOpportunityRow>(&update_sql)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Opportunity,
            entity_id: id,
            action: "opportunity_published",
            from_state: Some("draft"),
            to_state: Some("published"),
            reason: None,
        },
    )
    .await?;

    let used = count_used_places_tx(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(updated.into_dto(used)))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/opportunities/{id}/close",
    params(
        ("id" = Uuid, Path, description = "Opportunity ID")
    ),
    responses(
        (status = 200, description = "Opportunity closed", body = CouncilOpportunityDto),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Opportunity not found", body = crate::error::ErrorBody),
        (status = 409, description = "Only published opportunities can be closed", body = crate::error::ErrorBody)
    )
)]
pub async fn close_opportunity(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
) -> Result<Json<CouncilOpportunityDto>, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let lock_sql = format!("SELECT {OPP_COLUMNS} FROM opportunities WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilOpportunityRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if row.state != "published" {
        return Err(ApiError::Conflict(
            "Only published opportunities can be closed.".to_string(),
        ));
    }

    let update_sql = format!(
        r#"
        UPDATE opportunities
        SET state = 'closed',
            updated_at = now()
        WHERE id = $1
        RETURNING {OPP_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilOpportunityRow>(&update_sql)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Opportunity,
            entity_id: id,
            action: "opportunity_closed",
            from_state: Some("published"),
            to_state: Some("closed"),
            reason: None,
        },
    )
    .await?;

    let used = count_used_places_tx(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(updated.into_dto(used)))
}

#[derive(sqlx::FromRow)]
struct ActiveReferralRow {
    id: Uuid,
    state: String,
    owner_user_id: Option<Uuid>,
}

#[utoipa::path(
    post,
    path = "/api/v1/council/opportunities/{id}/cancel",
    params(
        ("id" = Uuid, Path, description = "Opportunity ID")
    ),
    request_body = CancelOpportunityPayload,
    responses(
        (status = 200, description = "Opportunity cancelled and active referrals cascaded", body = CouncilOpportunityDto),
        (status = 400, description = "Cancellation reason is required", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Opportunity not found", body = crate::error::ErrorBody),
        (status = 409, description = "Only draft or published opportunities can be cancelled", body = crate::error::ErrorBody)
    )
)]
pub async fn cancel_opportunity(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<CancelOpportunityPayload>,
) -> Result<Json<CouncilOpportunityDto>, ApiError> {
    require_council(&session)?;
    let reason = require_non_empty(&req.reason, "Cancellation reason")?;

    let mut tx = state.pool.begin().await?;
    let lock_sql = format!("SELECT {OPP_COLUMNS} FROM opportunities WHERE id = $1 FOR UPDATE");
    let row = sqlx::query_as::<_, CouncilOpportunityRow>(&lock_sql)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ApiError::NotFound)?;

    if !matches!(row.state.as_str(), "draft" | "published") {
        return Err(ApiError::Conflict(
            "Only draft or published opportunities can be cancelled.".to_string(),
        ));
    }

    let active_referrals = sqlx::query_as::<_, ActiveReferralRow>(
        r#"
        SELECT r.id, r.state, cr.user_id AS owner_user_id
        FROM referrals r
        INNER JOIN creative_records cr ON cr.id = r.creative_record_id
        WHERE r.opportunity_id = $1
          AND r.state IN (
              'interest', 'under_review', 'offered',
              'accepted', 'confirmed', 'awaiting_follow_up'
          )
        FOR UPDATE OF r
        "#,
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE referrals
        SET state = 'cancelled',
            status_reason = $1,
            updated_at = now()
        WHERE opportunity_id = $2
          AND state IN (
              'interest', 'under_review', 'offered',
              'accepted', 'confirmed', 'awaiting_follow_up'
          )
        "#,
    )
    .bind(reason)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    for referral in active_referrals {
        append_audit_event(
            &mut tx,
            AuditEventInput {
                actor_id: Some(session.user.id),
                actor_role: session.user.role.as_str(),
                via_coordinator_id: None,
                entity_type: AuditEntityType::Referral,
                entity_id: referral.id,
                action: "referral_cancelled",
                from_state: Some(&referral.state),
                to_state: Some("cancelled"),
                reason: Some(reason),
            },
        )
        .await?;

        enqueue_user_email_notification(
            &mut tx,
            referral.owner_user_id,
            "JUNTO: An opportunity was cancelled",
            "An opportunity linked to your referral was cancelled by the council. Sign in to JUNTO to read the reason.",
        )
        .await?;
    }

    let update_sql = format!(
        r#"
        UPDATE opportunities
        SET state = 'cancelled',
            cancel_reason = $1,
            updated_at = now()
        WHERE id = $2
        RETURNING {OPP_COLUMNS}
        "#
    );
    let updated = sqlx::query_as::<_, CouncilOpportunityRow>(&update_sql)
        .bind(reason)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Opportunity,
            entity_id: id,
            action: "opportunity_cancelled",
            from_state: Some(&row.state),
            to_state: Some("cancelled"),
            reason: Some(reason),
        },
    )
    .await?;

    let used = count_used_places_tx(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(updated.into_dto(used)))
}
