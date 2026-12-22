use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::{is_unique_violation, AuthenticatedSession};
use crate::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use crate::domain::policy::Role;
use crate::error::ApiError;
use crate::routes::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/council/guidance",
            get(list_council_guidance).post(create_guidance),
        )
        .route(
            "/api/v1/council/guidance/{id}",
            patch(update_guidance).delete(delete_guidance),
        )
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CouncilGuidanceItem {
    pub id: Uuid,
    pub slug: String,
    pub topic: String,
    pub title: String,
    pub summary: String,
    pub points: Vec<String>,
    pub source_label: String,
    pub last_reviewed: String,
    pub next_step_label: Option<String>,
    pub next_step_path: Option<String>,
    pub sort_order: i32,
    pub is_published: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GuidancePayload {
    pub slug: Option<String>,
    pub topic: String,
    pub title: String,
    pub summary: String,
    pub points: Vec<String>,
    pub source_label: String,
    pub last_reviewed: String,
    pub next_step_label: Option<String>,
    pub next_step_path: Option<String>,
    pub sort_order: Option<i32>,
    pub is_published: Option<bool>,
}

#[derive(sqlx::FromRow)]
struct GuidanceRow {
    id: Uuid,
    slug: String,
    topic: String,
    title: String,
    summary: String,
    points: Value,
    source_label: String,
    last_reviewed: String,
    next_step_label: Option<String>,
    next_step_path: Option<String>,
    sort_order: i32,
    is_published: bool,
    updated_at: DateTime<Utc>,
}

impl GuidanceRow {
    fn into_dto(self) -> CouncilGuidanceItem {
        let points: Vec<String> = serde_json::from_value(self.points).unwrap_or_default();
        CouncilGuidanceItem {
            id: self.id,
            slug: self.slug,
            topic: self.topic,
            title: self.title,
            summary: self.summary,
            points,
            source_label: self.source_label,
            last_reviewed: self.last_reviewed,
            next_step_label: self.next_step_label,
            next_step_path: self.next_step_path,
            sort_order: self.sort_order,
            is_published: self.is_published,
            updated_at: self.updated_at,
        }
    }
}

struct ValidatedGuidance {
    topic: String,
    title: String,
    summary: String,
    points: Vec<String>,
    source_label: String,
    last_reviewed: String,
    next_step_label: Option<String>,
    next_step_path: Option<String>,
    sort_order: i32,
    is_published: bool,
}

fn require_council(session: &AuthenticatedSession) -> Result<(), ApiError> {
    if session.user.role != Role::Council {
        return Err(ApiError::Forbidden);
    }
    Ok(())
}

fn clean_opt(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn validate_guidance(req: &GuidancePayload) -> Result<ValidatedGuidance, ApiError> {
    let topic = req.topic.trim();
    if !matches!(topic, "formalization" | "ip" | "support") {
        return Err(ApiError::BadRequest(
            "Topic must be formalization, ip, or support.".to_string(),
        ));
    }

    let title = req.title.trim();
    if title.is_empty() || title.chars().count() > 160 {
        return Err(ApiError::BadRequest(
            "Title is required (max 160 characters).".to_string(),
        ));
    }

    let summary = req.summary.trim();
    if summary.is_empty() || summary.chars().count() > 1000 {
        return Err(ApiError::BadRequest(
            "Summary is required (max 1000 characters).".to_string(),
        ));
    }

    let points: Vec<String> = req
        .points
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .map(ToString::to_string)
        .collect();
    if points.is_empty() {
        return Err(ApiError::BadRequest(
            "Add at least one non-empty guidance point.".to_string(),
        ));
    }

    let source_label = req.source_label.trim();
    if source_label.is_empty() || source_label.chars().count() > 160 {
        return Err(ApiError::BadRequest(
            "Source label is required (max 160 characters).".to_string(),
        ));
    }

    let last_reviewed = req.last_reviewed.trim();
    if last_reviewed.is_empty() || last_reviewed.chars().count() > 40 {
        return Err(ApiError::BadRequest(
            "Last reviewed date is required.".to_string(),
        ));
    }

    let next_step_label = clean_opt(req.next_step_label.as_deref());
    let next_step_path = clean_opt(req.next_step_path.as_deref());
    if let Some(ref path) = next_step_path {
        if !path.starts_with('/') || path.starts_with("//") {
            return Err(ApiError::BadRequest(
                "Next-step path must be a relative app path starting with '/'.".to_string(),
            ));
        }
    }

    Ok(ValidatedGuidance {
        topic: topic.to_string(),
        title: title.to_string(),
        summary: summary.to_string(),
        points,
        source_label: source_label.to_string(),
        last_reviewed: last_reviewed.to_string(),
        next_step_label,
        next_step_path,
        sort_order: req.sort_order.unwrap_or(100),
        is_published: req.is_published.unwrap_or(true),
    })
}

fn generate_slug(raw_slug: Option<&str>, title: &str) -> String {
    if let Some(custom) = clean_opt(raw_slug) {
        return custom
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
    }
    let prefix: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(40)
        .collect();
    let suffix = &Uuid::new_v4().simple().to_string()[..8];
    if prefix.is_empty() {
        format!("guide-{suffix}")
    } else {
        format!("guide-{prefix}-{suffix}")
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/council/guidance",
    responses(
        (status = 200, description = "All council guidance cards (published and draft)", body = [CouncilGuidanceItem]),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn list_council_guidance(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<Vec<CouncilGuidanceItem>>, ApiError> {
    require_council(&session)?;

    let rows = sqlx::query_as::<_, GuidanceRow>(
        r#"
        SELECT id, slug, topic, title, summary, points, source_label,
               last_reviewed, next_step_label, next_step_path,
               sort_order, is_published, updated_at
        FROM guidance_items
        ORDER BY sort_order ASC, created_at ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(rows.into_iter().map(GuidanceRow::into_dto).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/council/guidance",
    request_body = GuidancePayload,
    responses(
        (status = 201, description = "Guidance item created", body = CouncilGuidanceItem),
        (status = 400, description = "Validation error", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 409, description = "Duplicate guidance slug", body = crate::error::ErrorBody)
    )
)]
pub async fn create_guidance(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<GuidancePayload>,
) -> Result<(StatusCode, Json<CouncilGuidanceItem>), ApiError> {
    require_council(&session)?;
    let validated = validate_guidance(&req)?;
    let slug = generate_slug(req.slug.as_deref(), &validated.title);
    let points_json = serde_json::to_value(&validated.points)
        .map_err(|e| ApiError::Internal(format!("serialize guidance points: {e}")))?;

    let mut tx = state.pool.begin().await?;
    let row = sqlx::query_as::<_, GuidanceRow>(
        r#"
        INSERT INTO guidance_items (
            slug, topic, title, summary, points, source_label,
            last_reviewed, next_step_label, next_step_path,
            sort_order, is_published, updated_by_user_id
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        RETURNING id, slug, topic, title, summary, points, source_label,
                  last_reviewed, next_step_label, next_step_path,
                  sort_order, is_published, updated_at
        "#,
    )
    .bind(&slug)
    .bind(&validated.topic)
    .bind(&validated.title)
    .bind(&validated.summary)
    .bind(&points_json)
    .bind(&validated.source_label)
    .bind(&validated.last_reviewed)
    .bind(&validated.next_step_label)
    .bind(&validated.next_step_path)
    .bind(validated.sort_order)
    .bind(validated.is_published)
    .bind(session.user.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|err| {
        if is_unique_violation(&err) {
            ApiError::Conflict("A guidance item with this slug already exists.".to_string())
        } else {
            ApiError::Database(err)
        }
    })?;

    let to_state = if row.is_published {
        "published"
    } else {
        "draft"
    };
    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Guidance,
            entity_id: row.id,
            action: "guidance_created",
            from_state: None,
            to_state: Some(to_state),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row.into_dto())))
}

#[utoipa::path(
    patch,
    path = "/api/v1/council/guidance/{id}",
    params(
        ("id" = Uuid, Path, description = "Guidance item ID")
    ),
    request_body = GuidancePayload,
    responses(
        (status = 200, description = "Guidance item updated", body = CouncilGuidanceItem),
        (status = 400, description = "Validation error", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Guidance item not found", body = crate::error::ErrorBody)
    )
)]
pub async fn update_guidance(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
    Json(req): Json<GuidancePayload>,
) -> Result<Json<CouncilGuidanceItem>, ApiError> {
    require_council(&session)?;
    let validated = validate_guidance(&req)?;
    let points_json = serde_json::to_value(&validated.points)
        .map_err(|e| ApiError::Internal(format!("serialize guidance points: {e}")))?;

    let mut tx = state.pool.begin().await?;
    let prev_published: bool =
        sqlx::query_scalar("SELECT is_published FROM guidance_items WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ApiError::NotFound)?;

    let row = sqlx::query_as::<_, GuidanceRow>(
        r#"
        UPDATE guidance_items
        SET topic = $1,
            title = $2,
            summary = $3,
            points = $4,
            source_label = $5,
            last_reviewed = $6,
            next_step_label = $7,
            next_step_path = $8,
            sort_order = $9,
            is_published = $10,
            updated_by_user_id = $11,
            updated_at = now()
        WHERE id = $12
        RETURNING id, slug, topic, title, summary, points, source_label,
                  last_reviewed, next_step_label, next_step_path,
                  sort_order, is_published, updated_at
        "#,
    )
    .bind(&validated.topic)
    .bind(&validated.title)
    .bind(&validated.summary)
    .bind(&points_json)
    .bind(&validated.source_label)
    .bind(&validated.last_reviewed)
    .bind(&validated.next_step_label)
    .bind(&validated.next_step_path)
    .bind(validated.sort_order)
    .bind(validated.is_published)
    .bind(session.user.id)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    let from_state = if prev_published {
        "published"
    } else {
        "draft"
    };
    let to_state = if row.is_published {
        "published"
    } else {
        "draft"
    };
    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Guidance,
            entity_id: id,
            action: "guidance_updated",
            from_state: Some(from_state),
            to_state: Some(to_state),
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(Json(row.into_dto()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/council/guidance/{id}",
    params(
        ("id" = Uuid, Path, description = "Guidance item ID")
    ),
    responses(
        (status = 204, description = "Guidance item deleted"),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Guidance item not found", body = crate::error::ErrorBody)
    )
)]
pub async fn delete_guidance(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    require_council(&session)?;

    let mut tx = state.pool.begin().await?;
    let result = sqlx::query("DELETE FROM guidance_items WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Guidance,
            entity_id: id,
            action: "guidance_deleted",
            from_state: None,
            to_state: None,
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
