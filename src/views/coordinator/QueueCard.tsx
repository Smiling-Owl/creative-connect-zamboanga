import { useState } from 'react';
import { Link } from 'react-router';
import { Button, ConfirmDialog, StatusBadge } from '../../components/ui';
import type { IntakeFields, QueueItem } from '../../domain/types';
import { TRANSFER_LABEL } from '../../labels';
import { useDemo } from '../../state/store';

export function QueueCard({ item, sending, online, onRetry, onConflict }: { item: QueueItem; sending: boolean; online: boolean; onRetry: () => void; onConflict: (action: 'resubmit' | 'discard') => void }) {
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const record = item.recordId ? item.recordId : null;
  const label = sending ? TRANSFER_LABEL.sending : TRANSFER_LABEL[item.status];
  return <article className="queue-item"><div className="queue-title"><div><h3>{item.fields.displayName || 'Unnamed creative'}</h3><p>{item.deviceRef} · {item.kind === 'correction' ? 'Correction' : 'New application'}</p></div><StatusBadge label={label.label} tone={label.tone} /></div>
    <dl className="queue-meta"><div><dt>Attempts</dt><dd>{item.attempts}</dd></div><div><dt>Last error</dt><dd>{item.lastError ?? 'None'}</dd></div></dl>
    {item.status !== 'delivered' ? <p className="muted">The council has not received this.</p> : <p>Received by the council. {item.deliveredRecordId ? <Link to={`/coordinator/records/${item.deliveredRecordId}`}>Open the same record</Link> : null}</p>}
    {item.status === 'failed' ? <Button variant="secondary" disabled={!online || sending} onClick={onRetry}>Retry</Button> : null}
    {item.status === 'conflict' ? <>
      <p><strong>Needs attention — the council record changed since this was queued.</strong></p>
      {record ? <ConflictDiff item={item} /> : null}
      <div className="action-row"><Button onClick={() => onConflict('resubmit')}>Review and resubmit</Button><Button variant="secondary" onClick={() => setConfirmDiscard(true)}>Discard queued change</Button></div>
      <ConfirmDialog open={confirmDiscard} title="Discard queued change?" message="This removes the unsent correction from this device. The council record stays as it is." confirmLabel="Discard change" onCancel={() => setConfirmDiscard(false)} onConfirm={() => { setConfirmDiscard(false); onConflict('discard'); }} />
    </> : null}
  </article>;
}

export function ConflictDiff({ item }: { item: QueueItem }) {
  const { state } = useDemo();
  const record = item.recordId ? state.data.records.find((entry) => entry.id === item.recordId) : null;
  if (!record) return <p>The current council record is unavailable.</p>;
  const fields: Array<{ label: string; key: string; queued: string; current: string }> = [
    { label: 'Name for the council record', key: 'name', queued: item.fields.name, current: record.intake.name },
    { label: 'Display name', key: 'displayName', queued: item.fields.displayName, current: record.intake.displayName },
    { label: 'Creative domain', key: 'domain', queued: item.fields.domain, current: record.intake.domain },
    { label: 'Specific practice', key: 'practice', queued: item.fields.practice, current: record.intake.practice },
    { label: 'Skills', key: 'skills', queued: item.fields.skills.join(', '), current: record.intake.skills.join(', ') },
    { label: 'General location', key: 'area', queued: item.fields.area, current: record.intake.area },
    { label: 'Support interests', key: 'interests', queued: item.fields.interests.join(', ') || 'None selected', current: record.intake.interests.join(', ') || 'None selected' },
    { label: 'Follow-up arrangement', key: 'followUp', queued: describeFollowUp(item.fields.followUp), current: describeFollowUp(record.intake.followUp) },
    { label: 'Work evidence', key: 'evidence', queued: describeEvidence(item.fields), current: describeEvidence(record.intake) },
    { label: 'Information-use acknowledgment', key: 'acknowledged', queued: item.fields.acknowledged ? 'Acknowledged' : 'Not acknowledged', current: record.intake.acknowledged ? 'Acknowledged' : 'Not acknowledged' },
    { label: 'Public listing choice', key: 'optedIn', queued: item.optedIn ? 'Opted in' : 'Not opted in', current: record.optedIn ? 'Opted in' : 'Not opted in' },
  ];
  const changed = fields.filter(({ queued, current }) => queued !== current);
  return <div className="conflict-diff"><h4>Queued change and current council record</h4>{changed.length ? changed.map(({ label, key, queued, current }) => <div className="conflict-row" key={key}><strong>{label}</strong><div><span>Queued</span><p>{queued || 'Not provided'}</p></div><div><span>Current record</span><p>{current || 'Not provided'}</p></div></div>) : <p>The record’s displayed details match. Review still updates against its current version.</p>}</div>;
}

function describeFollowUp(followUp: IntakeFields['followUp']): string {
  return followUp.kind === 'coordinator_mediated' ? 'Coordinator-mediated' : `Person’s own channel: ${followUp.channelLabel}`;
}

function describeEvidence(fields: IntakeFields): string {
  return fields.evidence.map((item) => `${item.kind}: ${item.text} (${item.publicApproved ? 'may show publicly' : 'private'})`).join('; ') || 'No work evidence';
}
