import type { IntakeFields, IntakeSource } from '../../domain/types';

export const AREAS = ['Area 1 (broad, fictional)', 'Area 2 (broad, fictional)', 'Area 3 (broad, fictional)'];
export const INTERESTS = ['Portfolio feedback', 'Business guidance', 'Intellectual property information', 'Training and workshops', 'Referral opportunities'];

export function stepForField(field: string): 1 | 2 | 3 {
  if (['name', 'displayName', 'followUp'].includes(field)) return 1;
  if (['domain', 'subsector', 'practice', 'area', 'skills'].includes(field)) return 2;
  return 3;
}

export function domainExample(domain: string): string {
  switch (domain) {
    case 'Audiovisual Media': return 'Examples include film, television, animation, and podcasts.';
    case 'Digital Interactive Media': return 'Examples include apps, video games, and interactive XR.';
    case 'Creative Services': return 'Examples include advertising, marketing, and creative research.';
    case 'Design': return 'Examples include architecture, fashion, and product design.';
    case 'Publishing and Printed Media': return 'Examples include books, comics, and blogs.';
    case 'Performing Arts': return 'Examples include live music, dance, and theatre.';
    case 'Visual Arts': return 'Examples include painting, sculpture, and photography.';
    case 'Traditional Cultural Expressions': return 'Examples include crafts, culinary traditions, and festivals.';
    case 'Cultural Sites': return 'Examples include museum, library, and heritage exhibition work.';
    default: return 'Choose the main category for your work.';
  }
}

export function intakeKey(ownerId: string, localId: string | null): string {
  return `${ownerId}|${localId ?? 'new'}`;
}

export function blankFields(): IntakeFields {
  return {
    name: '',
    displayName: '',
    domain: '',
    subsector: '',
    practice: '',
    skills: [],
    area: '',
    interests: [],
    followUp: { kind: 'own_channel', channelLabel: '' },
    evidence: [],
    acknowledged: false,
  };
}

export function sourceForToday(at: string): IntakeSource {
  return { mode: 'self_service', siteId: null, coordinatorId: null, capturedOn: at.slice(0, 10) };
}
