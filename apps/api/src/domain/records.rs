use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::domain::taxonomy::is_valid_domain_and_subsector;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceItem {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub summary: String,
    pub approved_for_public: bool,
}

#[derive(Debug, Clone)]
pub struct IntakeInput<'a> {
    pub display_name: &'a str,
    pub legal_name: &'a str,
    pub domain: &'a str,
    pub subsector: &'a str,
    pub practice: &'a str,
    pub skills: &'a [String],
    pub general_location: &'a str,
    pub interests: &'a [String],
    pub followup_mode: &'a str,
    pub followup_channel: Option<&'a str>,
    pub evidence_items: &'a [EvidenceItem],
    pub acknowledged_info_use: bool,
    pub allow_coordinator_mediated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedIntake {
    pub display_name: String,
    pub legal_name: String,
    pub domain: String,
    pub subsector: String,
    pub practice: String,
    pub skills: Vec<String>,
    pub general_location: String,
    pub interests: Vec<String>,
    pub followup_mode: String,
    pub followup_channel: Option<String>,
    pub evidence_items: Vec<EvidenceItem>,
}

const VALID_EVIDENCE_KINDS: &[&str] = &["link", "sample", "assisted_description"];

/// Validates and normalizes intake or profile-update fields according to JUNTO domain rules.
pub fn validate_intake(input: &IntakeInput<'_>) -> Result<ValidatedIntake, String> {
    let display_name = input.display_name.trim();
    if display_name.is_empty() || display_name.chars().count() > 120 {
        return Err("Display name is required (max 120 characters).".to_string());
    }

    let legal_name = input.legal_name.trim();
    if legal_name.is_empty() || legal_name.chars().count() > 160 {
        return Err("Legal name for the council record is required.".to_string());
    }

    let domain = input.domain.trim();
    let subsector = input.subsector.trim();
    if !is_valid_domain_and_subsector(domain, subsector) {
        return Err(
            "Choose a valid creative domain and matching sub-sector.".to_string(),
        );
    }

    let practice = input.practice.trim();
    if practice.is_empty() || practice.chars().count() > 240 {
        return Err("Describe your specific creative practice.".to_string());
    }

    let general_location = input.general_location.trim();
    if general_location.is_empty() || general_location.chars().count() > 120 {
        return Err("General location is required.".to_string());
    }

    let mut skills: Vec<String> = Vec::new();
    for raw in input.skills {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Skills cannot be blank.".to_string());
        }
        if !skills.iter().any(|s| s.eq_ignore_ascii_case(trimmed)) {
            skills.push(trimmed.to_string());
        }
    }
    if skills.is_empty() {
        return Err("Add at least one skill.".to_string());
    }

    let interests: Vec<String> = input
        .interests
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect();

    if input.evidence_items.is_empty() {
        return Err("Add at least one piece of work evidence.".to_string());
    }
    let mut evidence_items: Vec<EvidenceItem> = Vec::with_capacity(input.evidence_items.len());
    for (idx, item) in input.evidence_items.iter().enumerate() {
        let kind = item.kind.trim();
        if !VALID_EVIDENCE_KINDS.contains(&kind) {
            return Err(
                "Evidence kind must be link, sample, or assisted_description.".to_string(),
            );
        }
        let label = item.label.trim();
        let summary = item.summary.trim();
        if label.is_empty() || summary.is_empty() {
            return Err(
                "Each work evidence item needs a label and description.".to_string(),
            );
        }
        let id = item.id.trim();
        let resolved_id = if id.is_empty() {
            format!("ev-{}", idx + 1)
        } else {
            id.to_string()
        };
        evidence_items.push(EvidenceItem {
            id: resolved_id,
            kind: kind.to_string(),
            label: label.to_string(),
            summary: summary.to_string(),
            approved_for_public: item.approved_for_public,
        });
    }

    let followup_mode = input.followup_mode.trim();
    let followup_channel = match followup_mode {
        "own_channel" => {
            let channel = input.followup_channel.map(str::trim).unwrap_or("");
            if channel.is_empty() {
                return Err(
                    "Provide a follow-up channel label for own-channel contact.".to_string(),
                );
            }
            Some(channel.to_string())
        }
        "coordinator_mediated" => {
            if !input.allow_coordinator_mediated {
                return Err(
                    "Coordinator-mediated follow-up is only available for assisted records."
                        .to_string(),
                );
            }
            None
        }
        _ => {
            return Err(
                "Follow-up mode must be own_channel or coordinator_mediated.".to_string(),
            );
        }
    };

    if !input.acknowledged_info_use {
        return Err(
            "Acknowledge how the council uses this record before submitting.".to_string(),
        );
    }

    Ok(ValidatedIntake {
        display_name: display_name.to_string(),
        legal_name: legal_name.to_string(),
        domain: domain.to_string(),
        subsector: subsector.to_string(),
        practice: practice.to_string(),
        skills,
        general_location: general_location.to_string(),
        interests,
        followup_mode: followup_mode.to_string(),
        followup_channel,
        evidence_items,
    })
}

/// Deterministic SHA-256 fingerprint of all public-facing creative profile fields.
///
/// Private fields (legal_name, followup_channel, interests, unapproved evidence) are excluded
/// so contact-only or legal-name edits never trigger public-content re-review.
pub fn public_content_fingerprint(
    display_name: &str,
    domain: &str,
    subsector: &str,
    practice: &str,
    skills: &[String],
    general_location: &str,
    evidence_items: &[EvidenceItem],
) -> String {
    let mut normalized_skills: Vec<String> = skills
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    normalized_skills.sort();
    normalized_skills.dedup();

    let mut public_evidence: Vec<(&str, &str, &str, &str)> = evidence_items
        .iter()
        .filter(|item| item.approved_for_public)
        .map(|item| {
            (
                item.id.trim(),
                item.kind.trim(),
                item.label.trim(),
                item.summary.trim(),
            )
        })
        .collect();
    public_evidence.sort();

    let payload = serde_json::json!({
        "displayName": display_name.trim(),
        "domain": domain.trim(),
        "subsector": subsector.trim(),
        "practice": practice.trim(),
        "skills": normalized_skills,
        "generalLocation": general_location.trim(),
        "publicEvidence": public_evidence,
    });

    let digest = Sha256::digest(payload.to_string().as_bytes());
    hex::encode(digest)
}

/// Directory listing predicate matching `context/architecture-context.md`.
pub fn is_listed(
    app_state: &str,
    opted_in: bool,
    public_review_state: &str,
    duplicate_linked_to_id: Option<Uuid>,
) -> bool {
    app_state == "verified"
        && opted_in
        && public_review_state == "approved"
        && duplicate_linked_to_id.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_evidence(approved: bool) -> EvidenceItem {
        EvidenceItem {
            id: "ev-1".to_string(),
            kind: "sample".to_string(),
            label: "Woven runner".to_string(),
            summary: "Natural-dyed cotton textile.".to_string(),
            approved_for_public: approved,
        }
    }

    #[test]
    fn validates_intake_and_rejects_invalid_fields() {
        let skills = vec!["weaving".to_string(), "  natural dyeing ".to_string()];
        let interests = vec!["grants".to_string()];
        let evidence = vec![sample_evidence(true)];

        let valid = IntakeInput {
            display_name: "Jun Reyes",
            legal_name: "Junberto Reyes",
            domain: "Traditional Cultural Expressions",
            subsector: "Arts and crafts",
            practice: "Handloom weaving",
            skills: &skills,
            general_location: "Demo District East",
            interests: &interests,
            followup_mode: "own_channel",
            followup_channel: Some("jun@demo.invalid"),
            evidence_items: &evidence,
            acknowledged_info_use: true,
            allow_coordinator_mediated: false,
        };
        let out = validate_intake(&valid).expect("valid intake");
        assert_eq!(out.skills, vec!["weaving", "natural dyeing"]);

        let mut bad_subsector = valid.clone();
        bad_subsector.subsector = "Painting";
        assert!(validate_intake(&bad_subsector).is_err());

        let mut no_ack = valid.clone();
        no_ack.acknowledged_info_use = false;
        assert!(validate_intake(&no_ack).is_err());

        let mut self_coord = valid.clone();
        self_coord.followup_mode = "coordinator_mediated";
        assert!(validate_intake(&self_coord).is_err());

        self_coord.allow_coordinator_mediated = true;
        assert!(validate_intake(&self_coord).is_ok());
    }

    #[test]
    fn fingerprint_ignores_private_evidence_and_tracks_public_changes() {
        let skills = vec!["weaving".to_string(), "dyeing".to_string()];
        let skills_reordered = vec!["Dyeing".to_string(), " weaving ".to_string()];
        let pub_only = vec![sample_evidence(true)];
        let pub_plus_private = vec![
            sample_evidence(true),
            EvidenceItem {
                id: "ev-2".to_string(),
                kind: "link".to_string(),
                label: "Private note".to_string(),
                summary: "Not public".to_string(),
                approved_for_public: false,
            },
        ];

        let fp1 = public_content_fingerprint(
            "Jun Reyes",
            "Traditional Cultural Expressions",
            "Arts and crafts",
            "Handloom weaving",
            &skills,
            "Demo District East",
            &pub_only,
        );
        let fp2 = public_content_fingerprint(
            "Jun Reyes",
            "Traditional Cultural Expressions",
            "Arts and crafts",
            "Handloom weaving",
            &skills_reordered,
            "Demo District East",
            &pub_plus_private,
        );
        assert_eq!(fp1, fp2);

        let fp_changed = public_content_fingerprint(
            "Jun Reyes",
            "Traditional Cultural Expressions",
            "Arts and crafts",
            "Updated handloom weaving",
            &skills,
            "Demo District East",
            &pub_only,
        );
        assert_ne!(fp1, fp_changed);
    }

    #[test]
    fn is_listed_requires_verified_opted_in_approved_and_not_alias() {
        assert!(is_listed("verified", true, "approved", None));
        assert!(!is_listed("received", true, "approved", None));
        assert!(!is_listed("verified", false, "approved", None));
        assert!(!is_listed("verified", true, "pending", None));
        assert!(!is_listed("verified", true, "approved", Some(Uuid::new_v4())));
    }
}
