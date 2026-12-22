use axum::extract::{Multipart, Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::{AuthenticatedSession, OptionalSession};
use crate::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use crate::domain::media::{process_upload, MAX_UPLOAD_BYTES};
use crate::domain::policy::{can, Action, Role, Target};
use crate::error::ApiError;
use crate::routes::AppState;

const PRESIGNED_URL_TTL_SECS: u64 = 300;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/uploads", post(upload_evidence))
        .route("/api/v1/uploads/{id}/url", get(get_upload_url))
        .route("/api/v1/uploads/{id}/download", get(download_upload))
        .route("/api/v1/records/{id}/uploads", get(list_record_uploads))
        .route(
            "/api/v1/council/uploads/{id}/takedown",
            post(takedown_upload),
        )
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UploadDto {
    pub id: Uuid,
    pub original_filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub exif_stripped: bool,
    pub approved_for_public: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PresignedUrlDto {
    pub url: String,
    pub expires_in_seconds: u64,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TakedownUploadPayload {
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TakedownUploadResponse {
    pub id: Uuid,
    pub taken_down_at: DateTime<Utc>,
    pub reason: String,
}

#[derive(sqlx::FromRow)]
pub(crate) struct UploadRow {
    id: Uuid,
    owner_user_id: Uuid,
    creative_record_id: Option<Uuid>,
    object_key: String,
    original_filename: String,
    content_type: String,
    size_bytes: i64,
    exif_stripped: bool,
    approved_for_public: bool,
    created_at: DateTime<Utc>,
}

impl UploadRow {
    pub(crate) fn into_dto(self) -> UploadDto {
        UploadDto {
            id: self.id,
            original_filename: self.original_filename,
            content_type: self.content_type,
            size_bytes: self.size_bytes,
            exif_stripped: self.exif_stripped,
            approved_for_public: self.approved_for_public,
            created_at: self.created_at,
        }
    }
}

fn sanitize_filename(raw: Option<&str>, fallback_ext: &str) -> String {
    let cleaned = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.rsplit(['/', '\\'])
                .next()
                .unwrap_or(s)
                .chars()
                .filter(|c| !c.is_control())
                .take(120)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty());

    cleaned.unwrap_or_else(|| format!("evidence.{fallback_ext}"))
}

async fn authorize_upload_read(
    pool: &PgPool,
    session: Option<&AuthenticatedSession>,
    upload: &UploadRow,
) -> Result<(), ApiError> {
    if let Some(sess) = session {
        if sess.user.role == Role::Council || upload.owner_user_id == sess.user.id {
            return Ok(());
        }
        if sess.user.role == Role::Coordinator {
            if let (Some(site_id), Some(record_id)) = (sess.user.site_id, upload.creative_record_id)
            {
                let matches_site: bool = sqlx::query_scalar(
                    r#"
                    SELECT EXISTS(
                        SELECT 1
                        FROM creative_records
                        WHERE id = $1
                          AND intake_site_id = $2
                    )
                    "#,
                )
                .bind(record_id)
                .bind(site_id)
                .fetch_one(pool)
                .await?;
                if matches_site {
                    return Ok(());
                }
            }
        }
    }

    if upload.approved_for_public {
        if let Some(record_id) = upload.creative_record_id {
            let publicly_listed: bool = sqlx::query_scalar(
                r#"
                SELECT EXISTS(
                    SELECT 1
                    FROM creative_records
                    WHERE id = $1
                      AND app_state = 'verified'
                      AND opted_in = true
                      AND public_review_state = 'approved'
                      AND duplicate_linked_to_id IS NULL
                )
                "#,
            )
            .bind(record_id)
            .fetch_one(pool)
            .await?;
            if publicly_listed {
                return Ok(());
            }
        }
    }

    Err(ApiError::Forbidden)
}

#[utoipa::path(
    post,
    path = "/api/v1/uploads",
    responses(
        (status = 201, description = "Evidence file validated, EXIF-stripped, and stored", body = UploadDto),
        (status = 400, description = "Invalid, unsupported, or oversized file", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Not permitted for role or record", body = crate::error::ErrorBody)
    )
)]
pub async fn upload_evidence(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<UploadDto>), ApiError> {
    if session.user.role == Role::Guest {
        return Err(ApiError::Forbidden);
    }

    let mut file_bytes: Option<Vec<u8>> = None;
    let mut raw_filename: Option<String> = None;
    let mut creative_record_id: Option<Uuid> = None;
    let mut approved_for_public = false;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(format!("Invalid multipart payload: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "file" => {
                raw_filename = field.file_name().map(ToString::to_string);
                let mut buf = Vec::new();
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|e| ApiError::BadRequest(format!("Failed to read upload: {e}")))?
                {
                    if buf.len().saturating_add(chunk.len()) > MAX_UPLOAD_BYTES {
                        return Err(ApiError::BadRequest(
                            "File exceeds the 5 MB upload limit.".to_string(),
                        ));
                    }
                    buf.extend_from_slice(&chunk);
                }
                file_bytes = Some(buf);
            }
            "creativeRecordId" => {
                let text = field
                    .text()
                    .await
                    .map_err(|_| ApiError::BadRequest("Invalid creativeRecordId.".to_string()))?;
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    let parsed = Uuid::parse_str(trimmed).map_err(|_| {
                        ApiError::BadRequest("Invalid creativeRecordId UUID.".to_string())
                    })?;
                    creative_record_id = Some(parsed);
                }
            }
            "approvedForPublic" => {
                let text = field
                    .text()
                    .await
                    .map_err(|_| ApiError::BadRequest("Invalid approvedForPublic.".to_string()))?;
                approved_for_public = matches!(
                    text.trim().to_ascii_lowercase().as_str(),
                    "true" | "1" | "yes"
                );
            }
            _ => {}
        }
    }

    if let Some(record_id) = creative_record_id {
        let rec: Option<(Option<Uuid>, Option<Uuid>)> =
            sqlx::query_as("SELECT user_id, intake_site_id FROM creative_records WHERE id = $1")
                .bind(record_id)
                .fetch_optional(&state.pool)
                .await?;
        let Some((owner_user_id, site_id)) = rec else {
            return Err(ApiError::NotFound);
        };
        let allowed = can(
            &session.actor(),
            Action::UpdateCreativeRecord,
            &Target {
                owner_user_id,
                site_id,
            },
        );
        if !allowed {
            return Err(ApiError::Forbidden);
        }
    }

    let Some(raw) = file_bytes else {
        return Err(ApiError::BadRequest(
            "Attach a file in the 'file' multipart field.".to_string(),
        ));
    };
    let processed = process_upload(&raw).map_err(ApiError::BadRequest)?;
    let filename = sanitize_filename(raw_filename.as_deref(), processed.extension);
    let upload_id = Uuid::new_v4();
    let object_key = format!("uploads/{upload_id}.{}", processed.extension);
    let size_bytes = i64::try_from(processed.bytes.len())
        .map_err(|_| ApiError::BadRequest("File size exceeds supported limit.".to_string()))?;

    state
        .storage
        .put(&object_key, &processed.bytes, processed.content_type)
        .await?;

    let row = sqlx::query_as::<_, UploadRow>(
        r#"
        INSERT INTO evidence_uploads (
            id, owner_user_id, creative_record_id, object_key, original_filename,
            content_type, size_bytes, sha256_hex, exif_stripped, approved_for_public
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        RETURNING id, owner_user_id, creative_record_id, object_key, original_filename,
                  content_type, size_bytes, exif_stripped, approved_for_public, created_at
        "#,
    )
    .bind(upload_id)
    .bind(session.user.id)
    .bind(creative_record_id)
    .bind(&object_key)
    .bind(&filename)
    .bind(processed.content_type)
    .bind(size_bytes)
    .bind(&processed.sha256_hex)
    .bind(processed.exif_stripped)
    .bind(approved_for_public)
    .fetch_one(&state.pool)
    .await?;

    Ok((StatusCode::CREATED, Json(row.into_dto())))
}

#[utoipa::path(
    get,
    path = "/api/v1/uploads/{id}/url",
    params(
        ("id" = Uuid, Path, description = "Upload ID")
    ),
    responses(
        (status = 200, description = "Short-lived download or presigned URL", body = PresignedUrlDto),
        (status = 403, description = "Not permitted to view this upload", body = crate::error::ErrorBody),
        (status = 404, description = "Upload not found", body = crate::error::ErrorBody)
    )
)]
pub async fn get_upload_url(
    State(state): State<AppState>,
    OptionalSession(session): OptionalSession,
    Path(id): Path<Uuid>,
) -> Result<Json<PresignedUrlDto>, ApiError> {
    let row = sqlx::query_as::<_, UploadRow>(
        r#"
        SELECT id, owner_user_id, creative_record_id, object_key, original_filename,
               content_type, size_bytes, exif_stripped, approved_for_public, created_at
        FROM evidence_uploads
        WHERE id = $1
          AND taken_down_at IS NULL
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound)?;

    authorize_upload_read(&state.pool, session.as_ref(), &row).await?;

    let url = state
        .storage
        .presigned_get_url(&row.object_key, PRESIGNED_URL_TTL_SECS)?
        .unwrap_or_else(|| format!("/api/v1/uploads/{id}/download"));

    Ok(Json(PresignedUrlDto {
        url,
        expires_in_seconds: PRESIGNED_URL_TTL_SECS,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/uploads/{id}/download",
    params(
        ("id" = Uuid, Path, description = "Upload ID")
    ),
    responses(
        (status = 200, description = "Raw stored file bytes"),
        (status = 403, description = "Not permitted to download this upload", body = crate::error::ErrorBody),
        (status = 404, description = "Upload not found", body = crate::error::ErrorBody)
    )
)]
pub async fn download_upload(
    State(state): State<AppState>,
    OptionalSession(session): OptionalSession,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let row = sqlx::query_as::<_, UploadRow>(
        r#"
        SELECT id, owner_user_id, creative_record_id, object_key, original_filename,
               content_type, size_bytes, exif_stripped, approved_for_public, created_at
        FROM evidence_uploads
        WHERE id = $1
          AND taken_down_at IS NULL
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound)?;

    authorize_upload_read(&state.pool, session.as_ref(), &row).await?;

    let bytes = state.storage.get(&row.object_key).await?;
    let content_type = HeaderValue::from_str(&row.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));

    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            ),
        ],
        bytes,
    )
        .into_response())
}

#[derive(sqlx::FromRow)]
struct RecordAccessRow {
    user_id: Option<Uuid>,
    intake_site_id: Option<Uuid>,
    evidence_items: Value,
}

#[utoipa::path(
    get,
    path = "/api/v1/records/{id}/uploads",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    responses(
        (status = 200, description = "Active evidence uploads linked to the creative record", body = [UploadDto]),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Not permitted to view this record's uploads", body = crate::error::ErrorBody),
        (status = 404, description = "Record not found", body = crate::error::ErrorBody)
    )
)]
pub async fn list_record_uploads(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(record_id): Path<Uuid>,
) -> Result<Json<Vec<UploadDto>>, ApiError> {
    let rec = sqlx::query_as::<_, RecordAccessRow>(
        r#"
        SELECT user_id, intake_site_id, evidence_items
        FROM creative_records
        WHERE id = $1
        "#,
    )
    .bind(record_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound)?;

    let allowed = can(
        &session.actor(),
        Action::ViewCreativeRecord,
        &Target {
            owner_user_id: rec.user_id,
            site_id: rec.intake_site_id,
        },
    );
    if !allowed {
        return Err(ApiError::Forbidden);
    }

    let item_ids: Vec<Uuid> = serde_json::from_value::<Vec<Value>>(rec.evidence_items)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| {
            item.get("id")
                .and_then(Value::as_str)
                .map(ToString::to_string)
        })
        .filter_map(|raw| Uuid::parse_str(raw.trim()).ok())
        .collect();

    let rows = sqlx::query_as::<_, UploadRow>(
        r#"
        SELECT id, owner_user_id, creative_record_id, object_key, original_filename,
               content_type, size_bytes, exif_stripped, approved_for_public, created_at
        FROM evidence_uploads
        WHERE taken_down_at IS NULL
          AND (creative_record_id = $1 OR id = ANY($2))
        ORDER BY created_at DESC
        "#,
    )
    .bind(record_id)
    .bind(&item_ids)
    .fetch_all(&state.pool)
    .await?;

    Ok(Json(rows.into_iter().map(UploadRow::into_dto).collect()))
}

#[derive(sqlx::FromRow)]
struct TakedownLockRow {
    id: Uuid,
    creative_record_id: Option<Uuid>,
    object_key: String,
    taken_down_at: Option<DateTime<Utc>>,
}

#[utoipa::path(
    post,
    path = "/api/v1/council/uploads/{id}/takedown",
    params(
        ("id" = Uuid, Path, description = "Upload ID")
    ),
    request_body = TakedownUploadPayload,
    responses(
        (status = 200, description = "Upload taken down, unlinked from record, audited, and deleted from storage", body = TakedownUploadResponse),
        (status = 400, description = "Takedown reason is required", body = crate::error::ErrorBody),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody),
        (status = 404, description = "Upload not found", body = crate::error::ErrorBody),
        (status = 409, description = "Upload was already taken down", body = crate::error::ErrorBody)
    )
)]
pub async fn takedown_upload(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(upload_id): Path<Uuid>,
    Json(req): Json<TakedownUploadPayload>,
) -> Result<Json<TakedownUploadResponse>, ApiError> {
    if session.user.role != Role::Council {
        return Err(ApiError::Forbidden);
    }

    let reason = req.reason.trim();
    if reason.is_empty() {
        return Err(ApiError::BadRequest(
            "Provide a clear reason before taking down an upload.".to_string(),
        ));
    }

    let mut tx = state.pool.begin().await?;
    let row = sqlx::query_as::<_, TakedownLockRow>(
        r#"
        SELECT id, creative_record_id, object_key, taken_down_at
        FROM evidence_uploads
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(upload_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::NotFound)?;

    if row.taken_down_at.is_some() {
        return Err(ApiError::Conflict(
            "This upload has already been taken down.".to_string(),
        ));
    }

    let taken_down_at: DateTime<Utc> = sqlx::query_scalar(
        r#"
        UPDATE evidence_uploads
        SET taken_down_at = now(),
            takedown_reason = $1,
            taken_down_by_user_id = $2
        WHERE id = $3
        RETURNING taken_down_at
        "#,
    )
    .bind(reason)
    .bind(session.user.id)
    .bind(row.id)
    .fetch_one(&mut *tx)
    .await?;

    let upload_id_str = row.id.to_string();
    let linked_record_ids: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id
        FROM creative_records
        WHERE id = $1
           OR EXISTS (
               SELECT 1
               FROM jsonb_array_elements(evidence_items) AS item
               WHERE item->>'id' = $2
           )
        FOR UPDATE
        "#,
    )
    .bind(row.creative_record_id)
    .bind(&upload_id_str)
    .fetch_all(&mut *tx)
    .await?;

    for rec_id in &linked_record_ids {
        sqlx::query(
            r#"
            UPDATE creative_records
            SET evidence_items = COALESCE(
                    (
                        SELECT jsonb_agg(item)
                        FROM jsonb_array_elements(evidence_items) AS item
                        WHERE item->>'id' <> $1
                    ),
                    '[]'::jsonb
                ),
                updated_at = now()
            WHERE id = $2
            "#,
        )
        .bind(&upload_id_str)
        .bind(rec_id)
        .execute(&mut *tx)
        .await?;
    }

    let audit_entity_id = row
        .creative_record_id
        .or_else(|| linked_record_ids.first().copied())
        .unwrap_or(row.id);

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: audit_entity_id,
            action: "upload_taken_down",
            from_state: Some("active"),
            to_state: Some("taken_down"),
            reason: Some(reason),
        },
    )
    .await?;

    tx.commit().await?;

    state.storage.delete(&row.object_key).await?;

    Ok(Json(TakedownUploadResponse {
        id: row.id,
        taken_down_at,
        reason: reason.to_string(),
    }))
}
