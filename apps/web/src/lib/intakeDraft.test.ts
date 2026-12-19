import { describe, expect, it } from 'vitest';
import {
  createDefaultDraft,
  parseCommaList,
  projectDraftPreview,
  validateIntakeStep,
} from './intakeDraft.svelte';

describe('intakeDraft helpers', () => {
  it('parses, trims, and deduplicates comma/newline lists', () => {
    expect(parseCommaList(' weaving, Natural Dyeing, weaving\npattern design , ')).toEqual([
      'weaving',
      'Natural Dyeing',
      'pattern design',
    ]);
  });

  it('projects an allow-listed public preview without private fields or unapproved evidence', () => {
    const draft = createDefaultDraft();
    draft.displayName = 'Mika Santos';
    draft.legalName = 'Mikaela Private Legal Name';
    draft.domain = 'Traditional Cultural Expressions';
    draft.subsector = 'Crafts';
    draft.practice = 'Handloom weaving';
    draft.skillsText = 'weaving, dyeing';
    draft.generalLocation = 'Area 1';
    draft.followupMode = 'own_channel';
    draft.followupChannel = 'private-phone@demo.invalid';
    draft.evidenceItems = [
      {
        id: 'ev-1',
        kind: 'sample',
        label: 'Public shawl sample',
        summary: 'Handwoven textile exhibited at barangay fair.',
        approvedForPublic: true,
      },
      {
        id: 'ev-2',
        kind: 'assisted_description',
        label: 'Private draft note',
        summary: 'Internal coordinator verification note — must stay private.',
        approvedForPublic: false,
      },
    ];

    const preview = projectDraftPreview(draft);
    const serialized = JSON.stringify(preview);

    expect(preview.displayName).toBe('Mika Santos');
    expect(preview.skills).toEqual(['weaving', 'dyeing']);
    expect(preview.evidence).toEqual([
      {
        id: 'ev-1',
        kind: 'sample',
        label: 'Public shawl sample',
        summary: 'Handwoven textile exhibited at barangay fair.',
      },
    ]);
    expect(serialized).not.toContain('Mikaela Private Legal Name');
    expect(serialized).not.toContain('private-phone@demo.invalid');
    expect(serialized).not.toContain('Private draft note');
    expect(serialized).not.toContain('must stay private');
  });

  it('validates steps 1-3 and blocks coordinator_mediated mode for self-service creatives', () => {
    const draft = createDefaultDraft();
    expect(validateIntakeStep(1, draft, 'creative').length).toBeGreaterThanOrEqual(3);

    draft.displayName = 'Jun';
    draft.legalName = 'Jun Reyes';
    draft.followupMode = 'coordinator_mediated';
    expect(validateIntakeStep(1, draft, 'creative').some((e) => e.fieldId === 'intake-followup-mode')).toBe(true);
    expect(validateIntakeStep(1, draft, 'coordinator')).toEqual([]);

    expect(validateIntakeStep(2, draft, 'creative').length).toBe(5);
    expect(validateIntakeStep(3, draft, 'creative').length).toBe(1);
  });
});
