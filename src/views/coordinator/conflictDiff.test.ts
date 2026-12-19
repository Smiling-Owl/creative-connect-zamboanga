import { describe, expect, it } from 'vitest';
import type { IntakeFields } from '../../domain/types';
import { buildConflictFields, changedConflictFields, describeEvidence, describeFollowUp } from './conflictDiff';

function fields(patch: Partial<IntakeFields> = {}): IntakeFields {
  return {
    name: 'Fictional Person',
    displayName: 'Fictional',
    domain: 'Design',
    subsector: 'Graphic and image design',
    practice: 'Illustration',
    skills: ['Drawing'],
    area: 'Area 1 (broad, fictional)',
    interests: ['Portfolio feedback'],
    followUp: { kind: 'own_channel', channelLabel: 'demo@example.invalid' },
    evidence: [{ id: 'e1', kind: 'sample', text: 'A drawing', publicApproved: false }],
    acknowledged: true,
    ...patch,
  };
}

describe('conflict diff helpers', () => {
  it('describes follow-up arrangements and evidence in plain text', () => {
    expect(describeFollowUp({ kind: 'coordinator_mediated', coordinatorId: 'coord-a' })).toBe('Coordinator-mediated');
    expect(describeFollowUp({ kind: 'own_channel', channelLabel: 'demo@example.invalid' })).toBe('Person’s own channel: demo@example.invalid');
    expect(describeEvidence(fields())).toBe('sample: A drawing (private)');
    expect(describeEvidence(fields({ evidence: [] }))).toBe('No work evidence');
  });

  it('reports only fields that differ between the queued and current record', () => {
    const current = fields();
    const queued = fields({ displayName: 'Changed', skills: ['Drawing', 'Painting'] });
    const changed = changedConflictFields(buildConflictFields({ fields: queued, optedIn: true }, { intake: current, optedIn: false }));
    expect(changed.map((field) => field.key)).toEqual(['displayName', 'skills', 'optedIn']);
    expect(changed.find((field) => field.key === 'optedIn')).toMatchObject({ queued: 'Opted in', current: 'Not opted in' });
  });

  it('returns no changes when queued and current details match', () => {
    const same = fields();
    expect(changedConflictFields(buildConflictFields({ fields: same, optedIn: false }, { intake: same, optedIn: false }))).toEqual([]);
  });
});
