export const CREATIVE_DOMAINS = [
  'Audiovisual Media',
  'Digital Interactive Media',
  'Creative Services',
  'Design',
  'Publishing and Printed Media',
  'Performing Arts',
  'Visual Arts',
  'Traditional Cultural Expressions',
  'Cultural Sites',
] as const;

export type CreativeDomain = (typeof CREATIVE_DOMAINS)[number];

export const CREATIVE_SUBSECTORS: Record<CreativeDomain, readonly string[]> = {
  'Audiovisual Media': [
    'Film and cinema',
    'Television and broadcast',
    'Animation and motion graphics',
    'Vlogs and online video',
    'Recorded music and music scoring',
    'Podcasts and audio content',
    'Educational and edutainment content',
  ],
  'Digital Interactive Media': [
    'Software and mobile apps',
    'Video games',
    'Virtual, augmented, and mixed reality',
    'Digitalized creative content',
  ],
  'Creative Services': [
    'Advertising and marketing',
    'Creative research and development',
    'Cultural and recreational services',
    'Live creative experiences',
  ],
  Design: [
    'Architecture',
    'Urban landscaping',
    'Interior and spatial planning',
    'Graphic and image design',
    'Fashion and accessory making',
    'Textile development',
    'Furniture making',
    'Jewelry making',
    'Footwear making',
    'Toy making',
  ],
  'Publishing and Printed Media': [
    'Books',
    'Blogs',
    'Comics and graphic novels',
    'Editorials and commentaries',
    'Magazines',
    'Other published media',
  ],
  'Performing Arts': [
    'Live music',
    'Theatre',
    'Musical theatre',
    'Dance',
    'Opera',
    'Circus',
    'Spoken word',
    'Puppetry',
  ],
  'Visual Arts': [
    'Painting',
    'Drawing',
    'Sculpture',
    'Photography',
    'Antiques',
    'Performance art',
    'Art toys',
    'Multimedia art and collage',
  ],
  'Traditional Cultural Expressions': [
    'Arts and crafts',
    'Gastronomy and culinary practices',
    'Cultural festivals',
    'Celebrations',
  ],
  'Cultural Sites': [
    'Historic buildings and town sites',
    'Archaeological sites',
    'Monumental sculpture and painting',
    'Museums',
    'Libraries',
    'Creative cities',
    'Performing arts venues',
    'Cultural exhibitions',
  ],
};

/** Demo sub-sector list drawn from RA 11904 Section 3; pending council confirmation. */
export const ALL_CREATIVE_SUBSECTORS = Object.values(CREATIVE_SUBSECTORS).flat();

export function isCreativeDomain(value: string): value is CreativeDomain {
  return (CREATIVE_DOMAINS as readonly string[]).includes(value);
}

export function creativeSubsectorsFor(domain: string): readonly string[] {
  return isCreativeDomain(domain) ? CREATIVE_SUBSECTORS[domain] : [];
}

export function isCreativeSubsector(domain: string, value: string): boolean {
  return isCreativeDomain(domain) && (CREATIVE_SUBSECTORS[domain] as readonly string[]).includes(value);
}
