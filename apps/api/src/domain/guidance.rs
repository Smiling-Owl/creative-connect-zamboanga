use serde::Serialize;
use utoipa::ToSchema;

pub const GUIDANCE_DISCLAIMER: &str = "Prepared demo guidance for council review. It is not legal advice, does not issue or approve permits, and is not a certification or a guarantee of work. Sources and wording must be confirmed by the council before real use.";

const SOURCE_LABEL: &str = "Example source — to be confirmed by the council";
const LAST_REVIEWED: &str = "2026-12-20";

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GuidanceTopicEntry {
    pub id: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GuidanceItem {
    pub id: &'static str,
    pub topic: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub points: &'static [&'static str],
    pub source_label: &'static str,
    pub last_reviewed: &'static str,
    pub next_step_label: Option<&'static str>,
    pub next_step_path: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GuidanceResponse {
    pub disclaimer: &'static str,
    pub topics: Vec<GuidanceTopicEntry>,
    pub items: Vec<GuidanceItem>,
}

/// Prepared demo guidance cards pending council confirmation.
pub fn guidance_response() -> GuidanceResponse {
    GuidanceResponse {
        disclaimer: GUIDANCE_DISCLAIMER,
        topics: vec![
            GuidanceTopicEntry {
                id: "formalization",
                label: "Registration and permits",
            },
            GuidanceTopicEntry {
                id: "ip",
                label: "Work and rights",
            },
            GuidanceTopicEntry {
                id: "support",
                label: "Support and referrals",
            },
        ],
        items: vec![
            GuidanceItem {
                id: "guide-council-registration",
                topic: "formalization",
                title: "Registering with the council",
                summary: "Registering records your creative practice so the council can consider you for support, activities, and referrals. It is separate from business registration and taxes.",
                points: &[
                    "You can register on your own or with a coordinator at a fictional demo site.",
                    "A polished portfolio website, business permit, or government ID is not required for this prototype.",
                    "Verification confirms council membership checks; it is not a quality rating or a promise of work.",
                ],
                source_label: SOURCE_LABEL,
                last_reviewed: LAST_REVIEWED,
                next_step_label: Some("Start or continue registration"),
                next_step_path: Some("/access?mode=signup"),
            },
            GuidanceItem {
                id: "guide-business-permits",
                topic: "formalization",
                title: "Business permits come from the issuing office",
                summary: "Business permits, clearances, and tax registrations are handled by the office that issues them, not by this council service. Requirements depend on the type and location of your practice.",
                points: &[
                    "Ask the issuing office to confirm the current requirements, fees, and deadlines for your situation.",
                    "Keep dated copies of applications, receipts, and renewal reminders.",
                    "A coordinator can help you ask the right office, but cannot approve or issue a permit.",
                ],
                source_label: SOURCE_LABEL,
                last_reviewed: LAST_REVIEWED,
                next_step_label: Some("Ask for registration help"),
                next_step_path: Some("/access?mode=help"),
            },
            GuidanceItem {
                id: "guide-practice-record",
                topic: "formalization",
                title: "Prepare a simple record of your practice",
                summary: "A short, current record makes council registration and conversations with other offices easier. Your record can be adjusted later through your profile.",
                points: &[
                    "Write what you make or do, your creative domain and sub-sector, and the skills you use.",
                    "List a few example works in plain words if you do not have an online portfolio.",
                    "Keep your general location current, but never enter a street address in the prototype.",
                ],
                source_label: SOURCE_LABEL,
                last_reviewed: LAST_REVIEWED,
                next_step_label: Some("See what intake asks for"),
                next_step_path: Some("/access?mode=signup"),
            },
            GuidanceItem {
                id: "guide-work-records",
                topic: "ip",
                title: "Keep dated records of your work",
                summary: "Dated drafts, original files, and written agreements help explain what you made and when. They are practical records, not a substitute for legal advice or registration.",
                points: &[
                    "Keep early drafts, final files, and dated notes for client or collaboration work.",
                    "Save briefs, messages, or simple agreements that describe who owns or may use the work.",
                    "Store copies in more than one place so a lost device does not erase your records.",
                ],
                source_label: SOURCE_LABEL,
                last_reviewed: LAST_REVIEWED,
                next_step_label: Some("Register your practice with the council"),
                next_step_path: Some("/access?mode=signup"),
            },
            GuidanceItem {
                id: "guide-copyright-questions",
                topic: "ip",
                title: "Copyright and ownership questions need an authorized adviser",
                summary: "This service does not register intellectual property or decide who owns a work. Questions about copyright, licensing, trademarks, or contracts should go to an authorized adviser.",
                points: &[
                    "Read the terms of a commission, contest, or collaboration before you sign or accept.",
                    "Ask before giving away rights you want to keep, and keep a copy of what you agreed.",
                    "The council can point you toward support, but it cannot give legal advice or guarantee protection.",
                ],
                source_label: SOURCE_LABEL,
                last_reviewed: LAST_REVIEWED,
                next_step_label: None,
                next_step_path: None,
            },
            GuidanceItem {
                id: "guide-registration-help",
                topic: "support",
                title: "Get help registering in person",
                summary: "A barangay or school coordinator can sit with you and help capture the same intake step by step. Assistance is not a substitute for your own choices or consent.",
                points: &[
                    "You can register without a portfolio website or personal device.",
                    "Ask for coordinator-mediated follow-up if you prefer the council to coordinate through a coordinator.",
                    "You choose whether to appear in the public directory; saying no does not affect support.",
                ],
                source_label: SOURCE_LABEL,
                last_reviewed: LAST_REVIEWED,
                next_step_label: Some("Ask for registration help"),
                next_step_path: Some("/access?mode=help"),
            },
            GuidanceItem {
                id: "guide-directory-visibility",
                topic: "support",
                title: "Choose whether to appear in the public directory",
                summary: "Your public listing is a separate choice and starts off. Only a verified, opted-in profile whose public content was approved appears in the directory.",
                points: &[
                    "Private contact details and work examples you did not mark for public display never appear publicly.",
                    "Turning listing off removes the directory entry without changing your membership or support eligibility.",
                    "Changed public details wait for council review before appearing again.",
                ],
                source_label: SOURCE_LABEL,
                last_reviewed: LAST_REVIEWED,
                next_step_label: Some("Start or sign in to your record"),
                next_step_path: Some("/access?mode=signup"),
            },
            GuidanceItem {
                id: "guide-opportunities",
                topic: "support",
                title: "Use opportunities and referrals to find support",
                summary: "Published opportunities show fictional clinics, workshops, and other support. A verified creative can express interest, and the council can also invite suitable creatives.",
                points: &[
                    "Each opportunity shows eligibility, cost, capacity, deadline, and the next step.",
                    "Accepting an offer does not reserve a place until the council confirms capacity and gives instructions.",
                    "Attendance is recorded separately from an offer and is never presented as paid work or income.",
                ],
                source_label: SOURCE_LABEL,
                last_reviewed: LAST_REVIEWED,
                next_step_label: Some("Browse opportunities"),
                next_step_path: Some("/opportunities"),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_all_eight_prepared_guidance_cards() {
        let resp = guidance_response();
        assert!(!resp.disclaimer.is_empty());
        assert_eq!(resp.topics.len(), 3);
        assert_eq!(resp.items.len(), 8);
        assert!(resp
            .items
            .iter()
            .all(|item| resp.topics.iter().any(|t| t.id == item.topic)));
    }
}
