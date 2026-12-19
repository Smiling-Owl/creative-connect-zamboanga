pub mod auth;

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgPool;
use utoipa::OpenApi;

use crate::auth::AuthUser;
use crate::domain::policy::Role;
use crate::domain::taxonomy::{taxonomy_entries, DomainTaxonomyEntry};
use crate::domain::types::{
    HealthResponse, PublicCreativeProfile, PublicEvidenceItem, PublicOpportunity,
};
use crate::error::ApiError;
use crate::routes::auth::{ClaimRequest, LoginRequest, SessionSummary, SignupRequest};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cookie_secure: bool,
}

#[derive(OpenApi)]
#[openapi(
    paths(
        health,
        get_taxonomy,
        list_public_directory,
        list_public_opportunities,
        auth::signup,
        auth::login,
        auth::logout,
        auth::me,
        auth::list_sessions,
        auth::revoke_session,
        auth::claim_account
    ),
    components(schemas(
        HealthResponse,
        DomainTaxonomyEntry,
        PublicCreativeProfile,
        PublicEvidenceItem,
        PublicOpportunity,
        AuthUser,
        Role,
        SignupRequest,
        LoginRequest,
        ClaimRequest,
        SessionSummary,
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
            "/api/v1/public/opportunities",
            get(list_public_opportunities),
        )
        .route("/api/v1/openapi.json", get(openapi_json))
        .merge(auth::router())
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
    q: Option<String>,
}

#[derive(sqlx::FromRow)]
struct DirectoryRow {
    id: uuid::Uuid,
    display_name: String,
    domain: String,
    subsector: String,
    practice: String,
    skills: Value,
    general_location: String,
    evidence_items: Value,
    updated_at: chrono::DateTime<chrono::Utc>,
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
        ORDER BY updated_at DESC
        LIMIT 100
        "#,
    )
    .bind(filter.domain.as_deref().filter(|s| !s.trim().is_empty()))
    .bind(filter.subsector.as_deref().filter(|s| !s.trim().is_empty()))
    .bind(filter.location.as_deref().filter(|s| !s.trim().is_empty()))
    .bind(filter.q.as_deref().filter(|s| !s.trim().is_empty()))
    .fetch_all(&state.pool)
    .await?;

    let profiles = rows
        .into_iter()
        .map(|row| {
            let skills: Vec<String> = serde_json::from_value(row.skills).unwrap_or_default();
            let raw_evidence: Vec<Value> =
                serde_json::from_value(row.evidence_items).unwrap_or_default();
            let evidence = raw_evidence
                .into_iter()
                .filter(|item| item.get("approvedForPublic").and_then(Value::as_bool) == Some(true))
                .filter_map(|item| serde_json::from_value::<PublicEvidenceItem>(item).ok())
                .collect();

            PublicCreativeProfile {
                id: row.id,
                display_name: row.display_name,
                domain: row.domain,
                subsector: row.subsector,
                practice: row.practice,
                skills,
                general_location: row.general_location,
                evidence,
                updated_at: row.updated_at,
                council_inquiry_route:
                    "Council-mediated inquiry (pending official ZCCC contact route)".to_string(),
            }
        })
        .collect();

    Ok(Json(profiles))
}

#[derive(sqlx::FromRow)]
struct OpportunityRow {
    id: uuid::Uuid,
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
        .map(|row| PublicOpportunity {
            id: row.id,
            title: row.title,
            kind: row.kind,
            provider_name: row.provider_name,
            description: row.description,
            eligibility: row.eligibility,
            cost: row.cost,
            capacity: row.capacity,
            deadline_date: row.deadline_date,
            delivery_location: row.delivery_location,
            next_step: row.next_step,
            contact_route: row.contact_route,
            state: row.state,
        })
        .collect();

    Ok(Json(items))
}
