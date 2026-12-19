import type { IntakeFields } from '../../domain/types';

export interface ConflictField {
  label: string;
  key: string;
  queued: string;
  current: string;
}

interface ConflictItem {
  fields: IntakeFields;
  optedIn: boolean;
}

interface ConflictRecord {
  intake: IntakeFields;
  optedIn: boolean;
}

export function describeFollowUp(followUp: IntakeFields['followUp']): string {
  return followUp.kind === 'coordinator_mediated' ? 'Coordinator-mediated' : `Person’s own channel: ${followUp.channelLabel}`;
}

export function describeEvidence(fields: IntakeFields): string {
  return fields.evidence.map((item) => `${item.kind}: ${item.text} (${item.publicApproved ? 'may show publicly' : 'private'})`).join('; ') || 'No work evidence';
}

export function buildConflictFields(item: ConflictItem, record: ConflictRecord): ConflictField[] {
  return [
    { label: 'Name for the council record', key: 'name', queued: item.fields.name, current: record.intake.name },
    { label: 'Display name', key: 'displayName', queued: item.fields.displayName, current: record.intake.displayName },
    { label: 'Creative domain', key: 'domain', queued: item.fields.domain, current: record.intake.domain },
    { label: 'Creative sub-sector', key: 'subsector', queued: item.fields.subsector, current: record.intake.subsector },
    { label: 'Specific practice', key: 'practice', queued: item.fields.practice, current: record.intake.practice },
    { label: 'Skills', key: 'skills', queued: item.fields.skills.join(', '), current: record.intake.skills.join(', ') },
    { label: 'General location', key: 'area', queued: item.fields.area, current: record.intake.area },
    { label: 'Support interests', key: 'interests', queued: item.fields.interests.join(', ') || 'None selected', current: record.intake.interests.join(', ') || 'None selected' },
    { label: 'Follow-up arrangement', key: 'followUp', queued: describeFollowUp(item.fields.followUp), current: describeFollowUp(record.intake.followUp) },
    { label: 'Work evidence', key: 'evidence', queued: describeEvidence(item.fields), current: describeEvidence(record.intake) },
    { label: 'Information-use acknowledgment', key: 'acknowledged', queued: item.fields.acknowledged ? 'Acknowledged' : 'Not acknowledged', current: record.intake.acknowledged ? 'Acknowledged' : 'Not acknowledged' },
    { label: 'Public listing choice', key: 'optedIn', queued: item.optedIn ? 'Opted in' : 'Not opted in', current: record.optedIn ? 'Opted in' : 'Not opted in' },
  ];
}

export function changedConflictFields(fields: ConflictField[]): ConflictField[] {
  return fields.filter(({ queued, current }) => queued !== current);
}
