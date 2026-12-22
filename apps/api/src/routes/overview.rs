use std::collections::HashMap;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::AuthenticatedSession;
use crate::domain::policy::Role;
use crate::error::ApiError;
use crate::routes::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/council/overview", get(get_council_overview))
        .route("/api/v1/notifications", get(list_notifications))
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PendingReviewsSummary {
    pub new_or_resubmitted: i64,
    pub under_review: i64,
    pub pending_profile_updates: i64,
    pub open_cases: i64,
    pub overdue: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecordsByStatusSummary {
    pub total: i64,
    pub received: i64,
    pub under_review: i64,
    pub changes_requested: i64,
    pub verified: i64,
    pub declined: i64,
    pub linked_aliases_excluded: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryCoverageSummary {
    pub verified_total: i64,
    pub listed: i64,
    pub private_verified: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OpportunitiesSummary {
    pub total: i64,
    pub draft: i64,
    pub published: i64,
    pub closed: i64,
    pub cancelled: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReferralsCurrentSummary {
    pub total: i64,
    pub interest: i64,
    pub under_review: i64,
    pub offered: i64,
    pub accepted: i64,
    pub confirmed: i64,
    pub completed: i64,
    pub did_not_attend: i64,
    pub awaiting_follow_up: i64,
    pub declined: i64,
    pub not_selected: i64,
    pub cancelled: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReferralFunnelSummary {
    pub base_started: i64,
    pub offered: i64,
    pub accepted: i64,
    pub confirmed: i64,
    pub attended: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionsSummary {
    pub unresolved_duplicates: i64,
    pub declined_records: i64,
    pub open_cases: i64,
    pub cancelled_referrals: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CoverageBySourceSummary {
    pub self_service: i64,
    pub assisted: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SiteCoverageItem {
    pub site_id: Uuid,
    pub site_name: String,
    pub record_count: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CouncilOverviewResponse {
    pub window_label: &'static str,
    pub excludes_device_drafts_note: &'static str,
    pub pending_reviews: PendingReviewsSummary,
    pub records_by_status: RecordsByStatusSummary,
    pub directory_coverage: DirectoryCoverageSummary,
    pub opportunities: OpportunitiesSummary,
    pub referrals_current: ReferralsCurrentSummary,
    pub referral_funnel: ReferralFunnelSummary,
    pub exceptions: ExceptionsSummary,
    pub coverage_by_source: CoverageBySourceSummary,
    pub coverage_by_site: Vec<SiteCoverageItem>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NotificationItem {
    pub id: i64,
    pub summary: String,
    pub link_path: String,
    pub entity_type: String,
    pub action: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NotificationsResponse {
    pub disclaimer: &'static str,
    pub items: Vec<NotificationItem>,
}

#[derive(sqlx::FromRow)]
struct RecordStatsRow {
    total: i64,
    received: i64,
    under_review: i64,
    pending_received: i64,
    pending_under_review: i64,
    changes_requested: i64,
    verified: i64,
    declined: i64,
    linked_aliases_excluded: i64,
    pending_profile_updates: i64,
    overdue: i64,
    listed: i64,
    unresolved_duplicates: i64,
    self_service: i64,
    assisted: i64,
}

#[derive(sqlx::FromRow)]
struct OpportunityStatsRow {
    total: i64,
    draft: i64,
    published: i64,
    closed: i64,
    cancelled: i64,
}

#[derive(sqlx::FromRow)]
struct SiteCoverageRow {
    site_id: Uuid,
    site_name: String,
    record_count: i64,
}

#[derive(sqlx::FromRow)]
struct ReferralStateRow {
    id: Uuid,
    state: String,
}

#[derive(sqlx::FromRow)]
struct ReferralEventRow {
    entity_id: Uuid,
    action: String,
    to_state: Option<String>,
}

#[derive(sqlx::FromRow)]
struct NotificationRow {
    id: i64,
    entity_type: String,
    entity_id: Uuid,
    action: String,
    created_at: DateTime<Utc>,
    related_record_id: Option<Uuid>,
    related_opportunity_id: Option<Uuid>,
}

fn is_offered_or_past(state: &str) -> bool {
    matches!(
        state,
        "offered"
            | "accepted"
            | "declined"
            | "confirmed"
            | "completed"
            | "did_not_attend"
            | "awaiting_follow_up"
    )
}

fn is_accepted_or_past(state: &str) -> bool {
    matches!(
        state,
        "accepted" | "confirmed" | "completed" | "did_not_attend" | "awaiting_follow_up"
    )
}

fn is_confirmed_or_past(state: &str) -> bool {
    matches!(
        state,
        "confirmed" | "completed" | "did_not_attend" | "awaiting_follow_up"
    )
}

/// Computes cumulative referral funnel stages from current states and chronological audit events.
pub fn compute_referral_funnel(
    referrals: &[(Uuid, String)],
    events: &[(Uuid, String, Option<String>)],
) -> ReferralFunnelSummary {
    let mut events_by_referral: HashMap<Uuid, Vec<(&str, Option<&str>)>> = HashMap::new();
    for (entity_id, action, to_state) in events {
        events_by_referral
            .entry(*entity_id)
            .or_default()
            .push((action.as_str(), to_state.as_deref()));
    }

    let mut offered = 0i64;
    let mut accepted = 0i64;
    let mut confirmed = 0i64;
    let mut attended = 0i64;

    for (ref_id, current_state) in referrals {
        let ref_events = events_by_referral
            .get(ref_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        if is_offered_or_past(current_state)
            || ref_events
                .iter()
                .any(|(_, to)| to.is_some_and(is_offered_or_past))
        {
            offered += 1;
        }

        if is_accepted_or_past(current_state)
            || ref_events
                .iter()
                .any(|(_, to)| to.is_some_and(is_accepted_or_past))
        {
            accepted += 1;
        }

        if is_confirmed_or_past(current_state)
            || ref_events
                .iter()
                .any(|(_, to)| to.is_some_and(is_confirmed_or_past))
        {
            confirmed += 1;
        }

        let is_attended = if ref_events.is_empty() {
            current_state == "completed"
        } else {
            let mut completed_flag = false;
            for (action, to_state) in ref_events {
                if *to_state == Some("completed") {
                    completed_flag = true;
                } else if *action == "outcome_corrected" {
                    completed_flag = false;
                }
            }
            completed_flag
        };
        if is_attended {
            attended += 1;
        }
    }

    ReferralFunnelSummary {
        base_started: referrals.len() as i64,
        offered,
        accepted,
        confirmed,
        attended,
    }
}

fn summarize_action(action: &str) -> &'static str {
    match action {
        "application_submitted" => "Application received by the council.",
        "application_resubmitted" => "Updated application resubmitted for review.",
        "review_started" => "Council review started for a creative record.",
        "changes_requested" => "Council requested changes on an application.",
        "application_verified" => "Creative membership verified by the council.",
        "application_declined" => "Application declined by the council with a recorded reason.",
        "profile_updated" | "coordinator_profile_updated" => "Creative profile details updated.",
        "visibility_changed" => "Public directory visibility preference updated.",
        "public_content_approved" => "Public directory profile content approved.",
        "public_content_changes_requested" => {
            "Council requested changes to public profile content."
        }
        "coordinator_followup_note" => "Coordinator recorded a follow-up note.",
        "claim_token_issued" => "Account claim token issued for an assisted record.",
        "account_claimed" => "Assisted creative record linked to an active account.",
        "human_review_requested" => "Human-review request opened on a declined application.",
        "withdrawal_requested" => "Withdrawal request opened and public listing turned off.",
        "profile_correction_requested" => "Profile correction case opened.",
        "review_reopened" => "Council reopened a declined application for review.",
        "decline_upheld" => "Council upheld the previous decline decision.",
        "case_resolved" => "Council resolved an open review case.",
        "duplicate_cleared" => "Duplicate flag cleared as a separate record.",
        "duplicate_linked" => "Duplicate record linked while preserving separate histories.",
        "internal_notes_updated" => "Council internal notes updated.",
        "opportunity_created" => "Draft opportunity created.",
        "opportunity_published" => "Opportunity published for verified creatives.",
        "opportunity_updated" => "Opportunity details updated.",
        "opportunity_closed" => "Opportunity closed to new interest.",
        "opportunity_cancelled" => "Opportunity cancelled and active referrals notified.",
        "referral_interest_expressed" => "Creative expressed interest in an opportunity.",
        "referral_invited" => "Council invited a verified creative to an opportunity.",
        "referral_review_started" => "Council started reviewing referral interest.",
        "referral_offered" => "Council offered an opportunity place.",
        "referral_not_selected" => "Referral marked not selected with a recorded reason.",
        "referral_accepted" => "Opportunity offer accepted; awaiting council confirmation.",
        "referral_declined" => "Opportunity offer declined.",
        "referral_confirmed" => "Opportunity place confirmed with practical instructions.",
        "referral_reconfirmation_required" => {
            "Material opportunity edit requires re-confirming a confirmed place."
        }
        "referral_withdrawn" => "Referral withdrawn.",
        "referral_cancelled" => "Referral cancelled due to opportunity cancellation.",
        "outcome_recorded" => "Support attendance outcome recorded.",
        "outcome_corrected" => "Recorded support outcome corrected by the council.",
        "outcome_correction_requested" => "Outcome correction request opened.",
        "record_anonymized" => "Withdrawn creative record anonymized under RA 10173.",
        "data_export_requested" => "Creative requested a personal data export.",
        "guidance_created" => "Council guidance item created.",
        "guidance_updated" => "Council guidance item updated.",
        "guidance_deleted" => "Council guidance item removed.",
        _ => "Record activity recorded.",
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/council/overview",
    responses(
        (status = 200, description = "Council operational overview and cumulative referral funnel", body = CouncilOverviewResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Council role required", body = crate::error::ErrorBody)
    )
)]
pub async fn get_council_overview(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<CouncilOverviewResponse>, ApiError> {
    if session.user.role != Role::Council {
        return Err(ApiError::Forbidden);
    }

    let record_stats = sqlx::query_as::<_, RecordStatsRow>(
        r#"
        SELECT
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL)::bigint AS total,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND app_state = 'received')::bigint AS received,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND app_state = 'under_review')::bigint AS under_review,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND anonymized_at IS NULL AND app_state = 'received')::bigint AS pending_received,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND anonymized_at IS NULL AND app_state = 'under_review')::bigint AS pending_under_review,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND app_state = 'changes_requested')::bigint AS changes_requested,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND app_state = 'verified')::bigint AS verified,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND app_state = 'declined')::bigint AS declined,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NOT NULL)::bigint AS linked_aliases_excluded,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND anonymized_at IS NULL AND update_pending = true)::bigint AS pending_profile_updates,
            count(*) FILTER (
                WHERE duplicate_linked_to_id IS NULL
                  AND anonymized_at IS NULL
                  AND app_state IN ('received', 'under_review')
                  AND latest_receipt_at <= now() - interval '5 days'
            )::bigint AS overdue,
            count(*) FILTER (
                WHERE duplicate_linked_to_id IS NULL
                  AND app_state = 'verified'
                  AND opted_in = true
                  AND public_review_state = 'approved'
            )::bigint AS listed,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND duplicate_flag = true)::bigint AS unresolved_duplicates,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND intake_source = 'self_service')::bigint AS self_service,
            count(*) FILTER (WHERE duplicate_linked_to_id IS NULL AND intake_source = 'assisted')::bigint AS assisted
        FROM creative_records
        "#,
    )
    .fetch_one(&state.pool)
    .await?;

    let open_cases: i64 =
        sqlx::query_scalar("SELECT count(*)::bigint FROM cases WHERE state = 'open'")
            .fetch_one(&state.pool)
            .await?;

    let opp_stats = sqlx::query_as::<_, OpportunityStatsRow>(
        r#"
        SELECT
            count(*)::bigint AS total,
            count(*) FILTER (WHERE state = 'draft')::bigint AS draft,
            count(*) FILTER (WHERE state = 'published')::bigint AS published,
            count(*) FILTER (WHERE state = 'closed')::bigint AS closed,
            count(*) FILTER (WHERE state = 'cancelled')::bigint AS cancelled
        FROM opportunities
        "#,
    )
    .fetch_one(&state.pool)
    .await?;

    let referral_rows = sqlx::query_as::<_, ReferralStateRow>("SELECT id, state FROM referrals")
        .fetch_all(&state.pool)
        .await?;

    let referral_events = sqlx::query_as::<_, ReferralEventRow>(
        r#"
        SELECT entity_id, action, to_state
        FROM audit_events
        WHERE entity_type = 'referral'
        ORDER BY id ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let mut current = ReferralsCurrentSummary {
        total: referral_rows.len() as i64,
        interest: 0,
        under_review: 0,
        offered: 0,
        accepted: 0,
        confirmed: 0,
        completed: 0,
        did_not_attend: 0,
        awaiting_follow_up: 0,
        declined: 0,
        not_selected: 0,
        cancelled: 0,
    };
    for row in &referral_rows {
        match row.state.as_str() {
            "interest" => current.interest += 1,
            "under_review" => current.under_review += 1,
            "offered" => current.offered += 1,
            "accepted" => current.accepted += 1,
            "confirmed" => current.confirmed += 1,
            "completed" => current.completed += 1,
            "did_not_attend" => current.did_not_attend += 1,
            "awaiting_follow_up" => current.awaiting_follow_up += 1,
            "declined" => current.declined += 1,
            "not_selected" => current.not_selected += 1,
            "cancelled" => current.cancelled += 1,
            _ => {}
        }
    }

    let ref_pairs: Vec<_> = referral_rows.into_iter().map(|r| (r.id, r.state)).collect();
    let event_triples: Vec<(Uuid, String, Option<String>)> = referral_events
        .into_iter()
        .map(|e| (e.entity_id, e.action, e.to_state))
        .collect();
    let referral_funnel = compute_referral_funnel(&ref_pairs, &event_triples);

    let site_rows = sqlx::query_as::<_, SiteCoverageRow>(
        r#"
        SELECT s.id AS site_id,
               s.name AS site_name,
               count(cr.id)::bigint AS record_count
        FROM sites s
        LEFT JOIN creative_records cr
               ON cr.intake_site_id = s.id
              AND cr.intake_source = 'assisted'
              AND cr.duplicate_linked_to_id IS NULL
        GROUP BY s.id, s.name
        ORDER BY s.name ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let coverage_by_site = site_rows
        .into_iter()
        .map(|r| SiteCoverageItem {
            site_id: r.site_id,
            site_name: r.site_name,
            record_count: r.record_count,
        })
        .collect();

    let private_verified = (record_stats.verified - record_stats.listed).max(0);
    let cancelled_referrals = current.cancelled;

    Ok(Json(CouncilOverviewResponse {
        window_label: "All received records to date",
        excludes_device_drafts_note:
            "Received council records only; coordinator device drafts and unsent queues are excluded.",
        pending_reviews: PendingReviewsSummary {
            new_or_resubmitted: record_stats.pending_received,
            under_review: record_stats.pending_under_review,
            pending_profile_updates: record_stats.pending_profile_updates,
            open_cases,
            overdue: record_stats.overdue,
        },
        records_by_status: RecordsByStatusSummary {
            total: record_stats.total,
            received: record_stats.received,
            under_review: record_stats.under_review,
            changes_requested: record_stats.changes_requested,
            verified: record_stats.verified,
            declined: record_stats.declined,
            linked_aliases_excluded: record_stats.linked_aliases_excluded,
        },
        directory_coverage: DirectoryCoverageSummary {
            verified_total: record_stats.verified,
            listed: record_stats.listed,
            private_verified,
        },
        opportunities: OpportunitiesSummary {
            total: opp_stats.total,
            draft: opp_stats.draft,
            published: opp_stats.published,
            closed: opp_stats.closed,
            cancelled: opp_stats.cancelled,
        },
        referrals_current: current,
        referral_funnel,
        exceptions: ExceptionsSummary {
            unresolved_duplicates: record_stats.unresolved_duplicates,
            declined_records: record_stats.declined,
            open_cases,
            cancelled_referrals,
        },
        coverage_by_source: CoverageBySourceSummary {
            self_service: record_stats.self_service,
            assisted: record_stats.assisted,
        },
        coverage_by_site,
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/notifications",
    responses(
        (status = 200, description = "Role-scoped in-app notifications derived from audit events", body = NotificationsResponse),
        (status = 401, description = "Not authenticated", body = crate::error::ErrorBody),
        (status = 403, description = "Not permitted for role", body = crate::error::ErrorBody)
    )
)]
pub async fn list_notifications(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<NotificationsResponse>, ApiError> {
    let rows = match session.user.role {
        Role::Creative => {
            sqlx::query_as::<_, NotificationRow>(
                r#"
                SELECT ae.id,
                       ae.entity_type,
                       ae.entity_id,
                       ae.action,
                       ae.created_at,
                       COALESCE(r.creative_record_id, c.creative_record_id) AS related_record_id,
                       r.opportunity_id AS related_opportunity_id
                FROM audit_events ae
                LEFT JOIN referrals r ON ae.entity_type = 'referral' AND r.id = ae.entity_id
                LEFT JOIN cases c ON ae.entity_type = 'case' AND c.id = ae.entity_id
                WHERE ae.action NOT IN ('internal_notes_updated', 'duplicate_cleared', 'duplicate_linked')
                  AND (
                    (
                      ae.entity_type = 'creative_record'
                      AND ae.entity_id IN (SELECT id FROM creative_records WHERE user_id = $1)
                    )
                    OR (
                      ae.entity_type = 'referral'
                      AND r.creative_record_id IN (SELECT id FROM creative_records WHERE user_id = $1)
                    )
                    OR (
                      ae.entity_type = 'case'
                      AND c.creative_record_id IN (SELECT id FROM creative_records WHERE user_id = $1)
                    )
                  )
                ORDER BY ae.id DESC
                LIMIT 15
                "#,
            )
            .bind(session.user.id)
            .fetch_all(&state.pool)
            .await?
        }
        Role::Coordinator => {
            let Some(site_id) = session.user.site_id else {
                return Err(ApiError::Forbidden);
            };
            sqlx::query_as::<_, NotificationRow>(
                r#"
                SELECT ae.id,
                       ae.entity_type,
                       ae.entity_id,
                       ae.action,
                       ae.created_at,
                       COALESCE(r.creative_record_id, c.creative_record_id) AS related_record_id,
                       r.opportunity_id AS related_opportunity_id
                FROM audit_events ae
                LEFT JOIN referrals r ON ae.entity_type = 'referral' AND r.id = ae.entity_id
                LEFT JOIN cases c ON ae.entity_type = 'case' AND c.id = ae.entity_id
                WHERE ae.action NOT IN ('internal_notes_updated', 'duplicate_cleared', 'duplicate_linked')
                  AND (
                    (
                      ae.entity_type = 'creative_record'
                      AND ae.entity_id IN (SELECT id FROM creative_records WHERE intake_site_id = $1)
                    )
                    OR (
                      ae.entity_type = 'referral'
                      AND r.creative_record_id IN (SELECT id FROM creative_records WHERE intake_site_id = $1)
                    )
                    OR (
                      ae.entity_type = 'case'
                      AND c.creative_record_id IN (SELECT id FROM creative_records WHERE intake_site_id = $1)
                    )
                  )
                ORDER BY ae.id DESC
                LIMIT 15
                "#,
            )
            .bind(site_id)
            .fetch_all(&state.pool)
            .await?
        }
        Role::Council => {
            sqlx::query_as::<_, NotificationRow>(
                r#"
                SELECT ae.id,
                       ae.entity_type,
                       ae.entity_id,
                       ae.action,
                       ae.created_at,
                       COALESCE(r.creative_record_id, c.creative_record_id) AS related_record_id,
                       r.opportunity_id AS related_opportunity_id
                FROM audit_events ae
                LEFT JOIN referrals r ON ae.entity_type = 'referral' AND r.id = ae.entity_id
                LEFT JOIN cases c ON ae.entity_type = 'case' AND c.id = ae.entity_id
                WHERE ae.entity_type IN ('creative_record', 'opportunity', 'referral', 'case')
                ORDER BY ae.id DESC
                LIMIT 15
                "#,
            )
            .fetch_all(&state.pool)
            .await?
        }
        Role::Guest => return Err(ApiError::Forbidden),
    };

    let items = rows
        .into_iter()
        .map(|row| {
            let link_path = match session.user.role {
                Role::Creative => {
                    if row.entity_type == "referral" {
                        "/me/referrals".to_string()
                    } else if matches!(
                        row.action.as_str(),
                        "visibility_changed"
                            | "profile_updated"
                            | "public_content_approved"
                            | "public_content_changes_requested"
                    ) {
                        "/me/profile".to_string()
                    } else {
                        "/me".to_string()
                    }
                }
                Role::Coordinator => {
                    if row.entity_type == "creative_record" {
                        format!("/coordinator/records/{}", row.entity_id)
                    } else if let Some(record_id) = row.related_record_id {
                        format!("/coordinator/records/{record_id}")
                    } else {
                        "/coordinator".to_string()
                    }
                }
                Role::Council => match row.entity_type.as_str() {
                    "creative_record" => format!("/council/applications/{}", row.entity_id),
                    "opportunity" => "/council/opportunities".to_string(),
                    "referral" => row
                        .related_opportunity_id
                        .map(|oid| format!("/council/referrals/{oid}"))
                        .unwrap_or_else(|| "/council/opportunities".to_string()),
                    "case" => row
                        .related_record_id
                        .map(|rid| format!("/council/applications/{rid}"))
                        .unwrap_or_else(|| "/council".to_string()),
                    _ => "/council".to_string(),
                },
                Role::Guest => "/".to_string(),
            };

            NotificationItem {
                id: row.id,
                summary: summarize_action(&row.action).to_string(),
                link_path,
                entity_type: row.entity_type,
                action: row.action,
                created_at: row.created_at,
            }
        })
        .collect();

    Ok(Json(NotificationsResponse {
        disclaimer: "In-app example — no SMS or email is sent.",
        items,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: Uuid, action: &str, to: &str) -> (Uuid, String, Option<String>) {
        (id, action.to_string(), Some(to.to_string()))
    }

    #[test]
    fn funnel_tracks_cumulative_stages_and_outcome_correction_reversal() {
        let r1 = Uuid::new_v4();
        let r2 = Uuid::new_v4();
        let referrals = vec![
            (r1, "did_not_attend".to_string()),
            (r2, "completed".to_string()),
        ];
        let events = vec![
            ev(r1, "referral_offered", "offered"),
            ev(r1, "referral_accepted", "accepted"),
            ev(r1, "referral_confirmed", "confirmed"),
            ev(r1, "outcome_recorded", "completed"),
            ev(r1, "outcome_corrected", "did_not_attend"),
            ev(r2, "referral_confirmed", "confirmed"),
            ev(r2, "outcome_recorded", "completed"),
            ev(r2, "outcome_corrected", "did_not_attend"),
            ev(r2, "outcome_corrected", "completed"),
        ];

        let funnel = compute_referral_funnel(&referrals, &events);
        assert_eq!(funnel.base_started, 2);
        assert_eq!(funnel.offered, 2);
        assert_eq!(funnel.accepted, 2);
        assert_eq!(funnel.confirmed, 2);
        assert_eq!(funnel.attended, 1);
    }
}
