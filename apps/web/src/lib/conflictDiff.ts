import type { CreativeRecordDetail, EvidenceItem, IntakePayload } from './api';

export interface ConflictDiffRow {
  field: string;
  label: string;
  localValue: string;
  serverValue: string;
}

function formatList(items: string[]): string {
  const cleaned = items.map((s) => s.trim()).filter(Boolean);
  return cleaned.length > 0 ? cleaned.join(', ') : '—';
}

function formatEvidence(items: EvidenceItem[]): string {
  if (items.length === 0) return 'None';
  return items
    .map(
      (item) =>
        `${item.label.trim()} (${item.kind}, ${item.approvedForPublic ? 'public' : 'private'})`,
    )
    .join('; ');
}

function formatFollowup(mode: string, channel: string | null | undefined): string {
  if (mode === 'coordinator_mediated') {
    return 'Coordinator-mediated';
  }
  return channel?.trim() ? `Own channel (${channel.trim()})` : 'Own channel';
}

export function buildConflictDiff(
  local: IntakePayload,
  server: CreativeRecordDetail,
): ConflictDiffRow[] {
  const comparisons: ConflictDiffRow[] = [
    {
      field: 'displayName',
      label: 'Display name',
      localValue: local.displayName.trim(),
      serverValue: server.displayName.trim(),
    },
    {
      field: 'legalName',
      label: 'Full name (private)',
      localValue: local.legalName.trim(),
      serverValue: server.legalName.trim(),
    },
    {
      field: 'domain',
      label: 'Creative domain',
      localValue: local.domain.trim(),
      serverValue: server.domain.trim(),
    },
    {
      field: 'subsector',
      label: 'Creative sub-sector',
      localValue: local.subsector.trim(),
      serverValue: server.subsector.trim(),
    },
    {
      field: 'practice',
      label: 'Specific practice',
      localValue: local.practice.trim(),
      serverValue: server.practice.trim(),
    },
    {
      field: 'skills',
      label: 'Skills',
      localValue: formatList(local.skills),
      serverValue: formatList(server.skills),
    },
    {
      field: 'generalLocation',
      label: 'General location',
      localValue: local.generalLocation.trim(),
      serverValue: server.generalLocation.trim(),
    },
    {
      field: 'interests',
      label: 'Interests',
      localValue: formatList(local.interests),
      serverValue: formatList(server.interests),
    },
    {
      field: 'followup',
      label: 'Follow-up arrangement',
      localValue: formatFollowup(local.followupMode, local.followupChannel),
      serverValue: formatFollowup(server.followupMode, server.followupChannel),
    },
    {
      field: 'evidenceItems',
      label: 'Work evidence',
      localValue: formatEvidence(local.evidenceItems),
      serverValue: formatEvidence(server.evidenceItems),
    },
    {
      field: 'optedIn',
      label: 'Public directory opt-in',
      localValue: local.optedIn ? 'Opted in' : 'Private',
      serverValue: server.optedIn ? 'Opted in' : 'Private',
    },
  ];

  return comparisons.filter((row) => row.localValue !== row.serverValue);
}
