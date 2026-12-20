use serde::Serialize;
use utoipa::ToSchema;

/// Statutory creative industry domains (RA 11904, Section 3).
pub const CREATIVE_DOMAINS: &[&str] = &[
    "Audiovisual Media",
    "Digital Interactive Media",
    "Creative Services",
    "Design",
    "Publishing and Printed Media",
    "Performing Arts",
    "Visual Arts",
    "Traditional Cultural Expressions",
    "Cultural Sites",
];

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DomainTaxonomyEntry {
    pub domain: &'static str,
    pub subsectors: &'static [&'static str],
}

/// Demo sub-sector list drawn from RA 11904 Section 3; pending council confirmation.
pub fn taxonomy_entries() -> Vec<DomainTaxonomyEntry> {
    vec![
        DomainTaxonomyEntry {
            domain: "Audiovisual Media",
            subsectors: &[
                "Film and cinema",
                "Television and broadcast",
                "Animation and motion graphics",
                "Vlogs and online video",
                "Recorded music and music scoring",
                "Podcasts and audio content",
                "Educational and edutainment content",
            ],
        },
        DomainTaxonomyEntry {
            domain: "Digital Interactive Media",
            subsectors: &[
                "Software and mobile apps",
                "Video games",
                "Virtual, augmented, and mixed reality",
                "Digitalized creative content",
            ],
        },
        DomainTaxonomyEntry {
            domain: "Creative Services",
            subsectors: &[
                "Advertising and marketing",
                "Creative research and development",
                "Cultural and recreational services",
                "Live creative experiences",
            ],
        },
        DomainTaxonomyEntry {
            domain: "Design",
            subsectors: &[
                "Architecture",
                "Urban landscaping",
                "Interior and spatial planning",
                "Graphic and image design",
                "Fashion and accessory making",
                "Textile development",
                "Furniture making",
                "Jewelry making",
                "Footwear making",
                "Toy making",
            ],
        },
        DomainTaxonomyEntry {
            domain: "Publishing and Printed Media",
            subsectors: &[
                "Books",
                "Blogs",
                "Comics and graphic novels",
                "Editorials and commentaries",
                "Magazines",
                "Other published media",
            ],
        },
        DomainTaxonomyEntry {
            domain: "Performing Arts",
            subsectors: &[
                "Live music",
                "Theatre",
                "Musical theatre",
                "Dance",
                "Opera",
                "Circus",
                "Spoken word",
                "Puppetry",
            ],
        },
        DomainTaxonomyEntry {
            domain: "Visual Arts",
            subsectors: &[
                "Painting",
                "Drawing",
                "Sculpture",
                "Photography",
                "Antiques",
                "Performance art",
                "Art toys",
                "Multimedia art and collage",
            ],
        },
        DomainTaxonomyEntry {
            domain: "Traditional Cultural Expressions",
            subsectors: &[
                "Arts and crafts",
                "Gastronomy and culinary practices",
                "Cultural festivals",
                "Celebrations",
            ],
        },
        DomainTaxonomyEntry {
            domain: "Cultural Sites",
            subsectors: &[
                "Historic buildings and town sites",
                "Archaeological sites",
                "Monumental sculpture and painting",
                "Museums",
                "Libraries",
                "Creative cities",
                "Performing arts venues",
                "Cultural exhibitions",
            ],
        },
    ]
}

pub fn is_valid_domain_and_subsector(domain: &str, subsector: &str) -> bool {
    taxonomy_entries()
        .iter()
        .find(|entry| entry.domain == domain)
        .is_some_and(|entry| entry.subsectors.contains(&subsector))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_domain_subsector_pairs() {
        assert!(is_valid_domain_and_subsector(
            "Traditional Cultural Expressions",
            "Gastronomy and culinary practices"
        ));
        assert!(!is_valid_domain_and_subsector(
            "Design",
            "Gastronomy and culinary practices"
        ));
        assert!(!is_valid_domain_and_subsector("Unknown", "Painting"));
    }

    #[test]
    fn covers_all_nine_statutory_domains() {
        let entries = taxonomy_entries();
        assert_eq!(entries.len(), 9);
        assert_eq!(CREATIVE_DOMAINS.len(), 9);
    }
}
