use sqlx::{Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditEntityType {
    CreativeRecord,
    Opportunity,
    Referral,
    Case,
    Account,
    Session,
    Guidance,
}

impl AuditEntityType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CreativeRecord => "creative_record",
            Self::Opportunity => "opportunity",
            Self::Referral => "referral",
            Self::Case => "case",
            Self::Account => "account",
            Self::Session => "session",
            Self::Guidance => "guidance",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AuditEventInput<'a> {
    pub actor_id: Option<Uuid>,
    pub actor_role: &'a str,
    pub via_coordinator_id: Option<Uuid>,
    pub entity_type: AuditEntityType,
    pub entity_id: Uuid,
    pub action: &'a str,
    pub from_state: Option<&'a str>,
    pub to_state: Option<&'a str>,
    pub reason: Option<&'a str>,
}

/// Appends a single immutable audit event inside the caller's SQLx transaction.
pub async fn append_audit_event(
    tx: &mut Transaction<'_, Postgres>,
    event: AuditEventInput<'_>,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar::<_, i64>(
        r#"
        INSERT INTO audit_events (
            actor_id,
            actor_role,
            via_coordinator_id,
            entity_type,
            entity_id,
            action,
            from_state,
            to_state,
            reason
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING id
        "#,
    )
    .bind(event.actor_id)
    .bind(event.actor_role)
    .bind(event.via_coordinator_id)
    .bind(event.entity_type.as_str())
    .bind(event.entity_id)
    .bind(event.action)
    .bind(event.from_state)
    .bind(event.to_state)
    .bind(event.reason)
    .fetch_one(&mut **tx)
    .await
}
