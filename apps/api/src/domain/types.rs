use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// Allow-listed work evidence item exposed in public directory projections.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicEvidenceItem {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub summary: String,
}

/// Allow-listed public creative profile.
/// Private fields (legal_name, followup_channel, internal_notes, unapproved evidence)
/// are intentionally excluded from this struct by construction.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicCreativeProfile {
    pub id: Uuid,
    pub display_name: String,
    pub domain: String,
    pub subsector: String,
    pub practice: String,
    pub skills: Vec<String>,
    pub general_location: String,
    pub evidence: Vec<PublicEvidenceItem>,
    pub updated_at: DateTime<Utc>,
    pub council_inquiry_route: String,
}

/// Allow-listed public opportunity view.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublicOpportunity {
    pub id: Uuid,
    pub title: String,
    pub kind: String,
    pub provider_name: String,
    pub description: String,
    pub eligibility: String,
    pub cost: String,
    pub capacity: i32,
    pub deadline_date: NaiveDate,
    pub delivery_location: String,
    pub next_step: String,
    pub contact_route: String,
    pub state: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub database: &'static str,
}
