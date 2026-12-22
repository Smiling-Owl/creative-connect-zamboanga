pub mod admin;
pub mod auth;
pub mod coordinator;
pub mod council;
pub mod exports;
pub mod guidance;
pub mod opportunities;
pub mod overview;
pub mod records;
pub mod referrals;
pub mod uploads;

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::middleware;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgPool;
use utoipa::OpenApi;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::domain::guidance::{
    guidance_topics, GuidanceItem, GuidanceResponse, GuidanceTopicEntry, GUIDANCE_DISCLAIMER,
};
use crate::domain::policy::Role;
use crate::domain::records::EvidenceItem;
use crate::domain::taxonomy::{taxonomy_entries, DomainTaxonomyEntry};
use crate::domain::types::{
    HealthResponse, PublicCreativeProfile, PublicEvidenceItem, PublicOpportunity,
};
use crate::error::ApiError;
use crate::metrics::{get_metrics, metrics_middleware, MetricsRegistry};
use crate::observability::ErrorReporter;
use crate::routes::admin::{
    resolve_council_inquiry_route, CreateSitePayload, InviteStaffPayload, PendingStaffInviteDto,
    RevokeSessionsResponse, ServiceSettingsDto, SiteDto, StaffInviteResponse, StaffListResponse,
    StaffMemberDto, UpdateServiceSettingsPayload, UpdateSitePayload, UpdateStaffPayload,
};
use crate::routes::auth::{
    AcceptStaffInviteRequest, ClaimRequest, LoginRequest, MessageResponse,
    PasswordResetConfirmPayload, PasswordResetRequestPayload, SessionSummary, SignupRequest,
};
use crate::routes::coordinator::{
    ClaimTokenResponse, CoordinatorNotePayload, CoordinatorProfileUpdatePayload,
    CoordinatorRecordResponse,
};
use crate::routes::council::{
    AnonymizeRecordResponse, ApproveRecordPayload, CouncilNotesPayload, CouncilQueueItem,
    CouncilRecordDetail, CouncilRecordResponse, JobSummaryDto, LinkedRecordHistory,
    PublicReviewPayload, ReasonPayload, ResolveCasePayload, ResolveDuplicatePayload,
};
use crate::routes::guidance::{CouncilGuidanceItem, GuidancePayload};
use crate::routes::opportunities::{
    CancelOpportunityPayload, CouncilOpportunityDto, OpportunityPayload,
};
use crate::routes::overview::{
    CouncilOverviewResponse, CoverageBySourceSummary, DirectoryCoverageSummary, ExceptionsSummary,
    NotificationItem, NotificationsResponse, OpportunitiesSummary, PendingReviewsSummary,
    RecordsByStatusSummary, ReferralFunnelSummary, ReferralsCurrentSummary, SiteCoverageItem,
};
use crate::routes::records::{
    AuditEventDto, CaseDto, CreateCasePayload, CreativeDataExportDto, CreativeHomeResponse,
    CreativeRecordDetail, ExportAccountDto, IntakePayload, UpdateRecordPayload, VisibilityPayload,
};
use crate::routes::referrals::{
    ConfirmReferralPayload, InviteCreativePayload, OpportunityReferralsResponse,
    RecordOutcomePayload, ReferralDto, ReferralReasonPayload, RespondReferralPayload,
    ReviewReferralPayload, VerifiedCandidateDto,
};
use crate::routes::uploads::{
    PresignedUrlDto, TakedownUploadPayload, TakedownUploadResponse, UploadDto,
};
use crate::security::{origin_csrf_middleware, security_headers_middleware, AuthRateLimiter};
use crate::storage::ObjectStorage;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cookie_secure: bool,
    pub allowed_origin: String,
    pub storage: ObjectStorage,
    pub rate_limiter: AuthRateLimiter,
    pub metrics: Arc<MetricsRegistry>,
    pub metrics_bearer_token: Option<String>,
    pub error_reporter: ErrorReporter,
}

impl AppState {
    pub fn new_for_test(pool: PgPool) -> Self {
        Self {
            pool,
            cookie_secure: false,
            allowed_origin: "http://localhost:5173".to_string(),
            storage: ObjectStorage::local_temp(),
            rate_limiter: AuthRateLimiter::with_limit(1000),
            metrics: MetricsRegistry::new_arc(),
            metrics_bearer_token: None,
            error_reporter: ErrorReporter::noop(),
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    paths(
        health,
        get_taxonomy,
        list_public_directory,
        get_public_directory_profile,
        list_public_opportunities,
        get_public_opportunity,
        get_public_guidance,
        auth::signup,
        auth::login,
        auth::logout,
        auth::me,
        auth::list_sessions,
        auth::revoke_session,
        auth::claim_account,
        auth::accept_staff_invite,
        auth::request_password_reset,
        auth::confirm_password_reset,
        records::create_record,
        records::get_my_record,
        records::export_my_data,
        records::get_record,
        records::update_record,
        records::set_visibility,
        records::create_case,
        coordinator::list_site_records,
        coordinator::get_site_record,
        coordinator::add_followup_note,
        coordinator::update_site_profile,
        coordinator::issue_claim_token,
        council::list_queue,
        council::get_council_record,
        council::update_internal_notes,
        council::start_review,
        council::approve_record,
        council::request_changes,
        council::decline_record,
        council::review_public_content,
        council::resolve_duplicate,
        council::anonymize_record,
        council::resolve_case,
        council::list_jobs,
        council::retry_job,
        opportunities::list_opportunities,
        opportunities::create_opportunity,
        opportunities::get_opportunity,
        opportunities::update_opportunity,
        opportunities::publish_opportunity,
        opportunities::close_opportunity,
        opportunities::cancel_opportunity,
        referrals::list_my_referrals,
        referrals::express_interest,
        referrals::respond_referral,
        referrals::withdraw_referral,
        referrals::request_outcome_correction,
        referrals::list_opportunity_referrals,
        referrals::invite_creative,
        referrals::review_referral,
        referrals::confirm_referral,
        referrals::record_outcome,
        overview::get_council_overview,
        overview::list_notifications,
        uploads::upload_evidence,
        uploads::get_upload_url,
        uploads::download_upload,
        uploads::list_record_uploads,
        uploads::takedown_upload,
        exports::export_records_csv,
        exports::export_referrals_csv,
        admin::list_sites,
        admin::create_site,
        admin::update_site,
        admin::list_staff,
        admin::invite_staff,
        admin::update_staff,
        admin::revoke_staff_sessions,
        admin::get_service_settings,
        admin::update_service_settings,
        guidance::list_council_guidance,
        guidance::create_guidance,
        guidance::update_guidance,
        guidance::delete_guidance
    ),
    components(schemas(
        HealthResponse,
        DomainTaxonomyEntry,
        PublicCreativeProfile,
        PublicEvidenceItem,
        PublicOpportunity,
        GuidanceTopicEntry,
        GuidanceItem,
        GuidanceResponse,
        AuthUser,
        Role,
        SignupRequest,
        LoginRequest,
        ClaimRequest,
        AcceptStaffInviteRequest,
        PasswordResetRequestPayload,
        PasswordResetConfirmPayload,
        MessageResponse,
        SessionSummary,
        EvidenceItem,
        IntakePayload,
        UpdateRecordPayload,
        VisibilityPayload,
        CreateCasePayload,
        CreativeRecordDetail,
        ExportAccountDto,
        CreativeDataExportDto,
        AuditEventDto,
        CaseDto,
        CreativeHomeResponse,
        CoordinatorRecordResponse,
        CoordinatorNotePayload,
        CoordinatorProfileUpdatePayload,
        ClaimTokenResponse,
        CouncilRecordDetail,
        CouncilQueueItem,
        LinkedRecordHistory,
        CouncilRecordResponse,
        CouncilNotesPayload,
        ApproveRecordPayload,
        ReasonPayload,
        PublicReviewPayload,
        ResolveDuplicatePayload,
        ResolveCasePayload,
        AnonymizeRecordResponse,
        CouncilGuidanceItem,
        GuidancePayload,
        CouncilOpportunityDto,
        OpportunityPayload,
        CancelOpportunityPayload,
        ReferralDto,
        VerifiedCandidateDto,
        OpportunityReferralsResponse,
        RespondReferralPayload,
        ReferralReasonPayload,
        InviteCreativePayload,
        ReviewReferralPayload,
        ConfirmReferralPayload,
        RecordOutcomePayload,
        PendingReviewsSummary,
        RecordsByStatusSummary,
        DirectoryCoverageSummary,
        OpportunitiesSummary,
        ReferralsCurrentSummary,
        ReferralFunnelSummary,
        ExceptionsSummary,
        CoverageBySourceSummary,
        SiteCoverageItem,
        CouncilOverviewResponse,
        NotificationItem,
        NotificationsResponse,
        JobSummaryDto,
        UploadDto,
        PresignedUrlDto,
        TakedownUploadPayload,
        TakedownUploadResponse,
        SiteDto,
        StaffMemberDto,
        PendingStaffInviteDto,
        StaffListResponse,
        StaffInviteResponse,
        RevokeSessionsResponse,
        CreateSitePayload,
        UpdateSitePayload,
        InviteStaffPayload,
        UpdateStaffPayload,
        ServiceSettingsDto,
        UpdateServiceSettingsPayload,
        crate::error::ErrorBody
    )),
    info(
        title = "JUNTO (Creative Connect Zamboanga) API",
        version = "0.1.0",
        description = "Pilot-readiness API for council creative onboarding, directory, and opportunity referrals."
    )
)]
pub struct ApiDoc;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/taxonomy", get(get_taxonomy))
        .route("/api/v1/public/directory", get(list_public_directory))
        .route(
            "/api/v1/public/directory/{id}",
            get(get_public_directory_profile),
        )
        .route(
            "/api/v1/public/opportunities",
            get(list_public_opportunities),
        )
        .route(
            "/api/v1/public/opportunities/{id}",
            get(get_public_opportunity),
        )
        .route("/api/v1/public/guidance", get(get_public_guidance))
        .route("/api/v1/openapi.json", get(openapi_json))
        .route("/metrics", get(get_metrics))
        .merge(auth::router())
        .merge(records::router())
        .merge(coordinator::router())
        .merge(council::router())
        .merge(opportunities::router())
        .merge(referrals::router())
        .merge(overview::router())
        .merge(uploads::router())
        .merge(exports::router())
        .merge(admin::router())
        .merge(guidance::router())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            origin_csrf_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            metrics_middleware,
        ))
        .layer(middleware::from_fn(security_headers_middleware))
        .with_state(state)
}

async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

#[utoipa::path(
    get,
    path = "/api/v1/health",
    responses(
        (status = 200, description = "Service and database health", body = HealthResponse)
    )
)]
async fn health(State(state): State<AppState>) -> Result<Json<HealthResponse>, ApiError> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(HealthResponse {
        status: "ok",
        service: "junto-api",
        database: "connected",
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/taxonomy",
    responses(
        (status = 200, description = "RA 11904 creative domains and sub-sectors", body = [DomainTaxonomyEntry])
    )
)]
async fn get_taxonomy() -> Json<Vec<DomainTaxonomyEntry>> {
    Json(taxonomy_entries())
}

#[derive(Debug, Deserialize)]
struct DirectoryQuery {
    domain: Option<String>,
    subsector: Option<String>,
    location: Option<String>,
    skill: Option<String>,
    q: Option<String>,
}

#[derive(sqlx::FromRow)]
struct DirectoryRow {
    id: Uuid,
    display_name: String,
    domain: String,
    subsector: String,
    practice: String,
    skills: Value,
    general_location: String,
    evidence_items: Value,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl DirectoryRow {
    fn into_public_profile(self, council_inquiry_route: String) -> PublicCreativeProfile {
        let skills: Vec<String> = serde_json::from_value(self.skills).unwrap_or_default();
        let raw_evidence: Vec<Value> =
            serde_json::from_value(self.evidence_items).unwrap_or_default();
        let evidence = raw_evidence
            .into_iter()
            .filter(|item| item.get("approvedForPublic").and_then(Value::as_bool) == Some(true))
            .filter_map(|item| serde_json::from_value::<PublicEvidenceItem>(item).ok())
            .collect();

        PublicCreativeProfile {
            id: self.id,
            display_name: self.display_name,
            domain: self.domain,
            subsector: self.subsector,
            practice: self.practice,
            skills,
            general_location: self.general_location,
            evidence,
            updated_at: self.updated_at,
            council_inquiry_route,
        }
    }
}

fn clean_filter(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}

#[utoipa::path(
    get,
    path = "/api/v1/public/directory",
    responses(
        (status = 200, description = "Verified, opted-in, public-content-approved profiles", body = [PublicCreativeProfile])
    )
)]
async fn list_public_directory(
    State(state): State<AppState>,
    Query(filter): Query<DirectoryQuery>,
) -> Result<Json<Vec<PublicCreativeProfile>>, ApiError> {
    let rows = sqlx::query_as::<_, DirectoryRow>(
        r#"
        SELECT id, display_name, domain, subsector, practice, skills, general_location, evidence_items, updated_at
        FROM creative_records
        WHERE app_state = 'verified'
          AND opted_in = true
          AND public_review_state = 'approved'
          AND duplicate_linked_to_id IS NULL
          AND ($1::text IS NULL OR domain = $1)
          AND ($2::text IS NULL OR subsector = $2)
          AND ($3::text IS NULL OR general_location = $3)
          AND (
            $4::text IS NULL
            OR display_name ILIKE '%' || $4 || '%'
            OR practice ILIKE '%' || $4 || '%'
            OR subsector ILIKE '%' || $4 || '%'
          )
          AND (
            $5::text IS NULL
            OR EXISTS (
              SELECT 1
              FROM jsonb_array_elements_text(skills) AS s(val)
              WHERE lower(s.val) = lower($5)
            )
          )
        ORDER BY updated_at DESC
        LIMIT 100
        "#,
    )
    .bind(clean_filter(filter.domain.as_deref()))
    .bind(clean_filter(filter.subsector.as_deref()))
    .bind(clean_filter(filter.location.as_deref()))
    .bind(clean_filter(filter.q.as_deref()))
    .bind(clean_filter(filter.skill.as_deref()))
    .fetch_all(&state.pool)
    .await?;

    let council_inquiry_route = resolve_council_inquiry_route(&state.pool).await?;
    let profiles = rows
        .into_iter()
        .map(|row| row.into_public_profile(council_inquiry_route.clone()))
        .collect();

    Ok(Json(profiles))
}

#[utoipa::path(
    get,
    path = "/api/v1/public/directory/{id}",
    params(
        ("id" = Uuid, Path, description = "Creative record ID")
    ),
    responses(
        (status = 200, description = "Allow-listed public creative profile", body = PublicCreativeProfile),
        (status = 404, description = "Profile not found or not publicly listed", body = crate::error::ErrorBody)
    )
)]
async fn get_public_directory_profile(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<PublicCreativeProfile>, ApiError> {
    let row = sqlx::query_as::<_, DirectoryRow>(
        r#"
        SELECT id, display_name, domain, subsector, practice, skills, general_location, evidence_items, updated_at
        FROM creative_records
        WHERE id = $1
          AND app_state = 'verified'
          AND opted_in = true
          AND public_review_state = 'approved'
          AND duplicate_linked_to_id IS NULL
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound)?;

    let council_inquiry_route = resolve_council_inquiry_route(&state.pool).await?;
    Ok(Json(row.into_public_profile(council_inquiry_route)))
}

#[derive(sqlx::FromRow)]
struct OpportunityRow {
    id: Uuid,
    title: String,
    kind: String,
    provider_name: String,
    description: String,
    eligibility: String,
    cost: String,
    capacity: i32,
    deadline_date: chrono::NaiveDate,
    delivery_location: String,
    next_step: String,
    contact_route: String,
    state: String,
}

impl OpportunityRow {
    fn into_public_opportunity(self) -> PublicOpportunity {
        PublicOpportunity {
            id: self.id,
            title: self.title,
            kind: self.kind,
            provider_name: self.provider_name,
            description: self.description,
            eligibility: self.eligibility,
            cost: self.cost,
            capacity: self.capacity,
            deadline_date: self.deadline_date,
            delivery_location: self.delivery_location,
            next_step: self.next_step,
            contact_route: self.contact_route,
            state: self.state,
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/public/opportunities",
    responses(
        (status = 200, description = "Published, closed, or cancelled opportunities", body = [PublicOpportunity])
    )
)]
async fn list_public_opportunities(
    State(state): State<AppState>,
) -> Result<Json<Vec<PublicOpportunity>>, ApiError> {
    let rows = sqlx::query_as::<_, OpportunityRow>(
        r#"
        SELECT id, title, kind, provider_name, description, eligibility, cost,
               capacity, deadline_date, delivery_location, next_step, contact_route, state
        FROM opportunities
        WHERE state IN ('published', 'closed', 'cancelled')
        ORDER BY deadline_date ASC
        LIMIT 100
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let items = rows
        .into_iter()
        .map(OpportunityRow::into_public_opportunity)
        .collect();

    Ok(Json(items))
}

#[utoipa::path(
    get,
    path = "/api/v1/public/opportunities/{id}",
    params(
        ("id" = Uuid, Path, description = "Opportunity ID")
    ),
    responses(
        (status = 200, description = "Public opportunity detail", body = PublicOpportunity),
        (status = 404, description = "Opportunity not found or draft", body = crate::error::ErrorBody)
    )
)]
async fn get_public_opportunity(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<PublicOpportunity>, ApiError> {
    let row = sqlx::query_as::<_, OpportunityRow>(
        r#"
        SELECT id, title, kind, provider_name, description, eligibility, cost,
               capacity, deadline_date, delivery_location, next_step, contact_route, state
        FROM opportunities
        WHERE id = $1
          AND state IN ('published', 'closed', 'cancelled')
        "#,
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or(ApiError::NotFound)?;

    Ok(Json(row.into_public_opportunity()))
}

#[derive(sqlx::FromRow)]
struct PublicGuidanceRow {
    slug: String,
    topic: String,
    title: String,
    summary: String,
    points: Value,
    source_label: String,
    last_reviewed: String,
    next_step_label: Option<String>,
    next_step_path: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/v1/public/guidance",
    responses(
        (status = 200, description = "Published guidance cards pending council review", body = GuidanceResponse)
    )
)]
async fn get_public_guidance(
    State(state): State<AppState>,
) -> Result<Json<GuidanceResponse>, ApiError> {
    let rows = sqlx::query_as::<_, PublicGuidanceRow>(
        r#"
        SELECT slug, topic, title, summary, points, source_label,
               last_reviewed, next_step_label, next_step_path
        FROM guidance_items
        WHERE is_published = true
        ORDER BY sort_order ASC, created_at ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|row| GuidanceItem {
            id: row.slug,
            topic: row.topic,
            title: row.title,
            summary: row.summary,
            points: serde_json::from_value(row.points).unwrap_or_default(),
            source_label: row.source_label,
            last_reviewed: row.last_reviewed,
            next_step_label: row.next_step_label,
            next_step_path: row.next_step_path,
        })
        .collect();

    Ok(Json(GuidanceResponse {
        disclaimer: GUIDANCE_DISCLAIMER,
        topics: guidance_topics(),
        items,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openapi_spec_registers_all_milestone_routes() {
        let doc = ApiDoc::openapi();
        let paths = &doc.paths.paths;
        assert!(paths.len() >= 40, "expected >= 40 OpenAPI paths");
        for required in [
            "/api/v1/records/me/export",
            "/api/v1/council/records/{id}/anonymize",
            "/api/v1/council/guidance",
            "/api/v1/council/sites",
            "/api/v1/council/uploads/{id}/takedown",
        ] {
            assert!(
                paths.contains_key(required),
                "missing OpenAPI path {required}"
            );
        }
    }
}
