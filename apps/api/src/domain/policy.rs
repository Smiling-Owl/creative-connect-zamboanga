use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Guest,
    Creative,
    Coordinator,
    Council,
}

impl Role {
    pub fn from_db(value: &str) -> Option<Self> {
        match value {
            "guest" => Some(Self::Guest),
            "creative" => Some(Self::Creative),
            "coordinator" => Some(Self::Coordinator),
            "council" => Some(Self::Council),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Guest => "guest",
            Self::Creative => "creative",
            Self::Coordinator => "coordinator",
            Self::Council => "council",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub user_id: Option<Uuid>,
    pub role: Role,
    pub site_id: Option<Uuid>,
}

impl Actor {
    pub fn guest() -> Self {
        Self {
            user_id: None,
            role: Role::Guest,
            site_id: None,
        }
    }

    pub fn authenticated(user_id: Uuid, role: Role, site_id: Option<Uuid>) -> Self {
        Self {
            user_id: Some(user_id),
            role,
            site_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    ViewPublic,
    ViewCreativeRecord,
    CreateSelfApplication,
    CreateAssistedApplication,
    UpdateCreativeRecord,
    UpdatePublicVisibility,
    IssueClaimToken,
    ReviewApplication,
    ApproveApplication,
    DeclineApplication,
    ResolveDuplicate,
    ApprovePublicContent,
    ManageOpportunity,
    ExpressInterest,
    OfferReferral,
    RespondReferral,
    ConfirmReferral,
    RecordOutcome,
    RequestCase,
    ResolveCase,
    ManageSession,
    GrantRole,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    pub owner_user_id: Option<Uuid>,
    pub site_id: Option<Uuid>,
}

/// Pure role and site authorization check matching `context/architecture-context.md`.
///
/// - `Guest`: public projections only.
/// - `Creative`: own record, referrals, cases, and sessions.
/// - `Coordinator`: records and relays assigned to their `site_id` only;
///   never approve, decline, resolve duplicates/cases, manage opportunities, or grant roles.
/// - `Council`: operational records, reviews, opportunities, referrals, cases, and session revocation.
pub fn can(actor: &Actor, action: Action, target: &Target) -> bool {
    if action == Action::ViewPublic {
        return true;
    }

    match actor.role {
        Role::Guest => false,
        Role::Creative => match action {
            Action::CreateSelfApplication => actor.user_id.is_some(),
            Action::ViewCreativeRecord
            | Action::UpdateCreativeRecord
            | Action::UpdatePublicVisibility
            | Action::ExpressInterest
            | Action::RespondReferral
            | Action::RequestCase
            | Action::ManageSession => {
                actor.user_id.is_some() && target.owner_user_id == actor.user_id
            }
            Action::ViewPublic
            | Action::CreateAssistedApplication
            | Action::IssueClaimToken
            | Action::ReviewApplication
            | Action::ApproveApplication
            | Action::DeclineApplication
            | Action::ResolveDuplicate
            | Action::ApprovePublicContent
            | Action::ManageOpportunity
            | Action::OfferReferral
            | Action::ConfirmReferral
            | Action::RecordOutcome
            | Action::ResolveCase
            | Action::GrantRole => false,
        },
        Role::Coordinator => match action {
            Action::ManageSession => {
                actor.user_id.is_some() && target.owner_user_id == actor.user_id
            }
            Action::CreateAssistedApplication
            | Action::ViewCreativeRecord
            | Action::UpdateCreativeRecord
            | Action::IssueClaimToken
            | Action::RespondReferral
            | Action::RequestCase => actor.site_id.is_some() && target.site_id == actor.site_id,
            Action::ViewPublic
            | Action::CreateSelfApplication
            | Action::UpdatePublicVisibility
            | Action::ReviewApplication
            | Action::ApproveApplication
            | Action::DeclineApplication
            | Action::ResolveDuplicate
            | Action::ApprovePublicContent
            | Action::ManageOpportunity
            | Action::ExpressInterest
            | Action::OfferReferral
            | Action::ConfirmReferral
            | Action::RecordOutcome
            | Action::ResolveCase
            | Action::GrantRole => false,
        },
        Role::Council => match action {
            Action::CreateSelfApplication
            | Action::CreateAssistedApplication
            | Action::ExpressInterest => false,
            Action::ViewPublic
            | Action::ViewCreativeRecord
            | Action::UpdateCreativeRecord
            | Action::UpdatePublicVisibility
            | Action::IssueClaimToken
            | Action::ReviewApplication
            | Action::ApproveApplication
            | Action::DeclineApplication
            | Action::ResolveDuplicate
            | Action::ApprovePublicContent
            | Action::ManageOpportunity
            | Action::OfferReferral
            | Action::RespondReferral
            | Action::ConfirmReferral
            | Action::RecordOutcome
            | Action::RequestCase
            | Action::ResolveCase
            | Action::ManageSession
            | Action::GrantRole => actor.user_id.is_some(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guest_can_only_view_public() {
        let guest = Actor::guest();
        let target = Target::default();

        assert!(can(&guest, Action::ViewPublic, &target));
        assert!(!can(&guest, Action::ViewCreativeRecord, &target));
        assert!(!can(&guest, Action::CreateSelfApplication, &target));
        assert!(!can(&guest, Action::ApproveApplication, &target));
        assert!(!can(&guest, Action::ManageSession, &target));
    }

    #[test]
    fn creative_is_limited_to_own_records_and_sessions() {
        let user_id = Uuid::new_v4();
        let other_id = Uuid::new_v4();
        let creative = Actor::authenticated(user_id, Role::Creative, None);

        let own = Target {
            owner_user_id: Some(user_id),
            site_id: None,
        };
        let other = Target {
            owner_user_id: Some(other_id),
            site_id: None,
        };

        assert!(can(&creative, Action::ViewPublic, &Target::default()));
        assert!(can(
            &creative,
            Action::CreateSelfApplication,
            &Target::default()
        ));
        assert!(can(&creative, Action::ViewCreativeRecord, &own));
        assert!(can(&creative, Action::UpdateCreativeRecord, &own));
        assert!(can(&creative, Action::UpdatePublicVisibility, &own));
        assert!(can(&creative, Action::ExpressInterest, &own));
        assert!(can(&creative, Action::RespondReferral, &own));
        assert!(can(&creative, Action::RequestCase, &own));
        assert!(can(&creative, Action::ManageSession, &own));

        assert!(!can(&creative, Action::ViewCreativeRecord, &other));
        assert!(!can(&creative, Action::ManageSession, &other));
        assert!(!can(&creative, Action::ApproveApplication, &own));
        assert!(!can(&creative, Action::DeclineApplication, &own));
        assert!(!can(&creative, Action::GrantRole, &own));
    }

    #[test]
    fn coordinator_is_scoped_to_assigned_site_and_cannot_approve_decline_or_grant() {
        let coord_id = Uuid::new_v4();
        let other_user_id = Uuid::new_v4();
        let site_a = Uuid::new_v4();
        let site_b = Uuid::new_v4();
        let coordinator = Actor::authenticated(coord_id, Role::Coordinator, Some(site_a));

        let same_site = Target {
            owner_user_id: Some(other_user_id),
            site_id: Some(site_a),
        };
        let other_site = Target {
            owner_user_id: Some(other_user_id),
            site_id: Some(site_b),
        };
        let own_session = Target {
            owner_user_id: Some(coord_id),
            site_id: None,
        };

        assert!(can(
            &coordinator,
            Action::CreateAssistedApplication,
            &same_site
        ));
        assert!(can(&coordinator, Action::ViewCreativeRecord, &same_site));
        assert!(can(&coordinator, Action::UpdateCreativeRecord, &same_site));
        assert!(can(&coordinator, Action::IssueClaimToken, &same_site));
        assert!(can(&coordinator, Action::RespondReferral, &same_site));
        assert!(can(&coordinator, Action::RequestCase, &same_site));
        assert!(can(&coordinator, Action::ManageSession, &own_session));

        assert!(!can(&coordinator, Action::ViewCreativeRecord, &other_site));
        assert!(!can(
            &coordinator,
            Action::CreateAssistedApplication,
            &other_site
        ));
        assert!(!can(&coordinator, Action::ManageSession, &same_site));
        assert!(!can(&coordinator, Action::ReviewApplication, &same_site));
        assert!(!can(&coordinator, Action::ApproveApplication, &same_site));
        assert!(!can(&coordinator, Action::DeclineApplication, &same_site));
        assert!(!can(&coordinator, Action::GrantRole, &same_site));
        assert!(!can(
            &coordinator,
            Action::UpdatePublicVisibility,
            &same_site
        ));
    }

    #[test]
    fn coordinator_without_site_cannot_access_site_scoped_actions() {
        let coordinator = Actor::authenticated(Uuid::new_v4(), Role::Coordinator, None);
        let no_site_target = Target::default();

        assert!(!can(
            &coordinator,
            Action::ViewCreativeRecord,
            &no_site_target
        ));
        assert!(!can(
            &coordinator,
            Action::CreateAssistedApplication,
            &no_site_target
        ));
    }

    #[test]
    fn council_can_operate_on_operational_records_and_any_session() {
        let council = Actor::authenticated(Uuid::new_v4(), Role::Council, None);
        let other_target = Target {
            owner_user_id: Some(Uuid::new_v4()),
            site_id: Some(Uuid::new_v4()),
        };

        assert!(can(&council, Action::ViewCreativeRecord, &other_target));
        assert!(can(&council, Action::ReviewApplication, &other_target));
        assert!(can(&council, Action::ApproveApplication, &other_target));
        assert!(can(&council, Action::DeclineApplication, &other_target));
        assert!(can(&council, Action::ResolveDuplicate, &other_target));
        assert!(can(&council, Action::ApprovePublicContent, &other_target));
        assert!(can(&council, Action::ManageOpportunity, &other_target));
        assert!(can(&council, Action::OfferReferral, &other_target));
        assert!(can(&council, Action::ConfirmReferral, &other_target));
        assert!(can(&council, Action::RecordOutcome, &other_target));
        assert!(can(&council, Action::ResolveCase, &other_target));
        assert!(can(&council, Action::ManageSession, &other_target));
        assert!(can(&council, Action::GrantRole, &other_target));
    }

    #[test]
    fn role_db_roundtrip() {
        for role in [
            Role::Guest,
            Role::Creative,
            Role::Coordinator,
            Role::Council,
        ] {
            assert_eq!(Role::from_db(role.as_str()), Some(role));
        }
        assert_eq!(Role::from_db("unknown"), None);
    }
}
