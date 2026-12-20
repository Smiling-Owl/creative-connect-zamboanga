use axum::extract::State;
use axum::http::{header, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::auth::AuthenticatedSession;
use crate::domain::audit::{append_audit_event, AuditEntityType, AuditEventInput};
use crate::domain::policy::Role;
use crate::domain::records::is_listed;
use crate::error::ApiError;
use crate::routes::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/council/export/records.csv",
            get(export_records_csv),
        )
        .route(
            "/api/v1/council/export/referrals.csv",
            get(export_referrals_csv),
        )
}

/// Neutralizes spreadsheet formula injection and applies RFC-4180 CSV quoting.
pub fn escape_csv_cell(raw: &str) -> String {
    let trimmed = raw.trim_start_matches(' ');
    let needs_formula_guard = raw.starts_with(['=', '+', '-', '@', '\t', '\r'])
        || trimmed.starts_with(['=', '+', '-', '@']);

    let guarded = if needs_formula_guard {
        format!("'{raw}")
    } else {
        raw.to_string()
    };

    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

fn push_csv_row(out: &mut String, cells: &[&str]) {
    for (idx, cell) in cells.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&escape_csv_cell(cell));
    }
    out.push_str("\r\n");
}

#[derive(sqlx::FromRow)]
struct ExportRecordRow {
    council_reference: Option<String>,
    display_name: String,
    domain: String,
    subsector: String,
    practice: String,
    general_location: String,
    intake_source: String,
    app_state: String,
    opted_in: bool,
    public_review_state: String,
    duplicate_linked_to_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct ExportReferralRow {
    referral_id: Uuid,
    council_reference: Option<String>,
    creative_display_name: String,
    opportunity_title: String,
    opportunity_state: String,
    origin: String,
    referral_state: String,
    status_reason: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[utoipa::path(
    get,
    path = "/api/v1/council/export/records.csv",
    responses(
        (status = 200, description = "Audited CSV export of non-alias creative records (excludes internal notes)"),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn export_records_csv(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiError> {
    if session.user.role != Role::Council {
        return Err(ApiError::Forbidden);
    }

    let mut tx = state.pool.begin().await?;

    let rows = sqlx::query_as::<_, ExportRecordRow>(
        r#"
        SELECT council_reference, display_name, domain, subsector, practice,
               general_location, intake_source, app_state, opted_in,
               public_review_state, duplicate_linked_to_id, created_at, updated_at
        FROM creative_records
        WHERE duplicate_linked_to_id IS NULL
        ORDER BY created_at DESC
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::CreativeRecord,
            entity_id: session.user.id,
            action: "csv_export_records",
            from_state: None,
            to_state: None,
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;

    let mut csv = String::new();
    push_csv_row(
        &mut csv,
        &[
            "council_reference",
            "display_name",
            "domain",
            "subsector",
            "practice",
            "general_location",
            "intake_source",
            "app_state",
            "opted_in",
            "public_review_state",
            "is_listed",
            "created_at",
            "updated_at",
        ],
    );

    for row in rows {
        let listed = is_listed(
            &row.app_state,
            row.opted_in,
            &row.public_review_state,
            row.duplicate_linked_to_id,
        );
        let opted_in_str = if row.opted_in { "true" } else { "false" };
        let listed_str = if listed { "true" } else { "false" };
        let created = row.created_at.to_rfc3339();
        let updated = row.updated_at.to_rfc3339();
        push_csv_row(
            &mut csv,
            &[
                row.council_reference.as_deref().unwrap_or(""),
                &row.display_name,
                &row.domain,
                &row.subsector,
                &row.practice,
                &row.general_location,
                &row.intake_source,
                &row.app_state,
                opted_in_str,
                &row.public_review_state,
                listed_str,
                &created,
                &updated,
            ],
        );
    }

    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/csv; charset=utf-8"),
            ),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=\"junto-records.csv\""),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            ),
        ],
        csv,
    )
        .into_response())
}

#[utoipa::path(
    get,
    path = "/api/v1/council/export/referrals.csv",
    responses(
        (status = 200, description = "Audited CSV export of opportunity referrals"),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn export_referrals_csv(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiError> {
    if session.user.role != Role::Council {
        return Err(ApiError::Forbidden);
    }

    let mut tx = state.pool.begin().await?;

    let rows = sqlx::query_as::<_, ExportReferralRow>(
        r#"
        SELECT r.id AS referral_id,
               cr.council_reference,
               cr.display_name AS creative_display_name,
               o.title AS opportunity_title,
               o.state AS opportunity_state,
               r.origin,
               r.state AS referral_state,
               r.status_reason,
               r.created_at,
               r.updated_at
        FROM referrals r
        INNER JOIN creative_records cr ON cr.id = r.creative_record_id
        INNER JOIN opportunities o ON o.id = r.opportunity_id
        ORDER BY r.created_at DESC
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;

    append_audit_event(
        &mut tx,
        AuditEventInput {
            actor_id: Some(session.user.id),
            actor_role: session.user.role.as_str(),
            via_coordinator_id: None,
            entity_type: AuditEntityType::Referral,
            entity_id: session.user.id,
            action: "csv_export_referrals",
            from_state: None,
            to_state: None,
            reason: None,
        },
    )
    .await?;

    tx.commit().await?;

    let mut csv = String::new();
    push_csv_row(
        &mut csv,
        &[
            "referral_id",
            "council_reference",
            "creative_display_name",
            "opportunity_title",
            "opportunity_state",
            "origin",
            "referral_state",
            "status_reason",
            "created_at",
            "updated_at",
        ],
    );

    for row in rows {
        let ref_id = row.referral_id.to_string();
        let created = row.created_at.to_rfc3339();
        let updated = row.updated_at.to_rfc3339();
        push_csv_row(
            &mut csv,
            &[
                &ref_id,
                row.council_reference.as_deref().unwrap_or(""),
                &row.creative_display_name,
                &row.opportunity_title,
                &row.opportunity_state,
                &row.origin,
                &row.referral_state,
                row.status_reason.as_deref().unwrap_or(""),
                &created,
                &updated,
            ],
        );
    }

    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/csv; charset=utf-8"),
            ),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=\"junto-referrals.csv\""),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, no-store"),
            ),
        ],
        csv,
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutralizes_csv_formula_injection_and_quotes_special_chars() {
        assert_eq!(
            escape_csv_cell("=CMD|' /C calc'!A0"),
            "'=CMD|' /C calc'!A0"
        );
        assert_eq!(escape_csv_cell("+SUM(A1:A2)"), "'+SUM(A1:A2)");
        assert_eq!(escape_csv_cell("-2+3"), "'-2+3");
        assert_eq!(escape_csv_cell("@HYPERLINK(1)"), "'@HYPERLINK(1)");
        assert_eq!(escape_csv_cell("\t=1+1"), "'\t=1+1");
        assert_eq!(
            escape_csv_cell("Weaving, \"Natural\""),
            "\"Weaving, \"\"Natural\"\"\""
        );
        assert_eq!(escape_csv_cell("Plain text"), "Plain text");
    }
}
