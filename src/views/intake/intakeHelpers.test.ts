import { describe, expect, it } from 'vitest';
import { AREAS, INTERESTS, blankFields, domainExample, intakeKey, sourceForToday, stepForField } from './intakeHelpers';

describe('intake helpers', () => {
  it('maps fields to the right intake step and focus target', () => {
    expect(stepForField('name')).toBe(1);
    expect(stepForField('followUp')).toBe(1);
    expect(stepForField('domain')).toBe(2);
    expect(stepForField('subsector')).toBe(2);
    expect(stepForField('skills')).toBe(2);
    expect(stepForField('evidence')).toBe(3);
    expect(stepForField('acknowledged')).toBe(3);
  });

  it('provides a domain example and a safe fallback', () => {
    expect(domainExample('Design')).toContain('architecture');
    expect(domainExample('Unknown domain')).toBe('Choose the main category for your work.');
  });

  it('builds stable intake keys and blank fields', () => {
    expect(intakeKey('person-jun', 'draft-1')).toBe('person-jun|draft-1');
    expect(intakeKey('person-jun', null)).toBe('person-jun|new');
    expect(blankFields()).toMatchObject({ name: '', domain: '', subsector: '', skills: [], acknowledged: false });
    expect(blankFields().followUp).toEqual({ kind: 'own_channel', channelLabel: '' });
  });

  it('keeps fictional locations and source metadata deterministic', () => {
    expect(AREAS).toHaveLength(3);
    expect(INTERESTS).toContain('Training and workshops');
    expect(sourceForToday('2026-10-26T09:00:00.000Z')).toEqual({
      mode: 'self_service',
      siteId: null,
      coordinatorId: null,
      capturedOn: '2026-10-26',
    });
  });
});
