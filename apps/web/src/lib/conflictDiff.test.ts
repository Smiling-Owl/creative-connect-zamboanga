import { describe, expect, it } from 'vitest';
import type { CreativeRecordDetail, IntakePayload } from './api';
import { buildConflictDiff } from './conflictDiff';

const baseLocal: IntakePayload = {
  displayName: 'Mika Santos',
  legalName: 'Mikaela Santos',
  domain: 'Traditional Cultural Expressions',
  subsector: 'Crafts',
  practice: 'Handloom weaving',
  skills: ['weaving', 'dyeing'],
  generalLocation: 'Area 1',
  interests: ['workshops'],
  followupMode: 'coordinator_mediated',
  followupChannel: null,
  evidenceItems: [
    {
      id: 'ev-1',
      kind: 'assisted_description',
      label: 'Woven textile sample',
      summary: 'Shown at barangay hall.',
      approvedForPublic: false,
    },
  ],
  acknowledgedInfoUse: true,
  optedIn: false,
};

const baseServer: CreativeRecordDetail = {
  id: 'rec-1',
  userId: null,
  councilReference: 'CCZ-0001',
  displayName: 'Mika Santos',
  legalName: 'Mikaela Santos',
  domain: 'Traditional Cultural Expressions',
  subsector: 'Crafts',
  practice: 'Handloom weaving',
  skills: ['weaving', 'dyeing'],
  generalLocation: 'Area 1',
  interests: ['workshops'],
  followupMode: 'coordinator_mediated',
  followupChannel: null,
  followupCoordinatorId: 'coord-1',
  evidenceItems: [
    {
      id: 'ev-1',
      kind: 'assisted_description',
      label: 'Woven textile sample',
      summary: 'Shown at barangay hall.',
      approvedForPublic: false,
    },
  ],
  intakeSource: 'assisted',
  intakeSiteId: 'site-a',
  intakeCoordinatorId: 'coord-1',
  acknowledgedInfoUse: true,
  accountState: 'none',
  version: 2,
  appState: 'changes_requested',
  receivedAt: '2026-12-20T00:00:00Z',
  latestReceiptAt: '2026-12-20T00:00:00Z',
  duplicateFlag: false,
  duplicateLinkedToId: null,
  updatePending: false,
  updateReason: null,
  optedIn: false,
  publicReviewState: 'not_submitted',
  isListed: false,
  anonymizedAt: null,
  createdAt: '2026-12-20T00:00:00Z',
  updatedAt: '2026-12-20T01:00:00Z',
};

describe('conflictDiff', () => {
  it('returns an empty diff when local and server records match', () => {
    expect(buildConflictDiff(baseLocal, baseServer)).toEqual([]);
  });

  it('returns only changed fields with readable local and server values', () => {
    const localChanged: IntakePayload = {
      ...baseLocal,
      practice: 'Natural-dye handloom weaving',
      generalLocation: 'Area 2',
      skills: ['weaving', 'natural dyeing'],
    };

    const rows = buildConflictDiff(localChanged, baseServer);
    expect(rows.map((r) => r.field)).toEqual(['practice', 'skills', 'generalLocation']);
    expect(rows[0]).toEqual({
      field: 'practice',
      label: 'Specific practice',
      localValue: 'Natural-dye handloom weaving',
      serverValue: 'Handloom weaving',
    });
  });
});
