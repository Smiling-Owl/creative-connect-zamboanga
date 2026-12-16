import { useState } from 'react';
import { Link } from 'react-router';
import { Button, ConfirmDialog, StatusBadge } from '../../components/ui';
import type { QueueItem } from '../../domain/types';
import { TRANSFER_LABEL } from '../../labels';
import { useDemo } from '../../state/store';
import { buildConflictFields, changedConflictFields } from './conflictDiff';

export function QueueCard({
  item,
  sending,
  online,
  onRetry,
  onConflict,
}: {
  item: QueueItem;
  sending: boolean;
  online: boolean;
  onRetry: () => void;
  onConflict: (action: 'resubmit' | 'discard') => void;
}) {
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const record = item.recordId ? item.recordId : null;
  const label = sending ? TRANSFER_LABEL.sending : TRANSFER_LABEL[item.status];
  return (
    <article className="queue-item">
      <div className="queue-title">
        <div>
          <h3>{item.fields.displayName || 'Unnamed creative'}</h3>
          <p>
            {item.deviceRef} · {item.kind === 'correction' ? 'Correction' : 'New application'}
          </p>
        </div>
        <StatusBadge label={label.label} tone={label.tone} />
      </div>
      <dl className="queue-meta">
        <div>
          <dt>Attempts</dt>
          <dd>{item.attempts}</dd>
        </div>
        <div>
          <dt>Last error</dt>
          <dd>{item.lastError ?? 'None'}</dd>
        </div>
      </dl>
      {item.status !== 'delivered' ? (
        <p className="muted">The council has not received this.</p>
      ) : (
        <p>
          Received by the council.{' '}
          {item.deliveredRecordId ? (
            <Link to={`/coordinator/records/${item.deliveredRecordId}`}>Open the same record</Link>
          ) : null}
        </p>
      )}
      {item.status === 'failed' ? (
        <Button variant="secondary" disabled={!online || sending} onClick={onRetry}>
          Retry
        </Button>
      ) : null}
      {item.status === 'conflict' ? (
        <>
          <p>
            <strong>Needs attention — the council record changed since this was queued.</strong>
          </p>
          {record ? <ConflictDiff item={item} /> : null}
          <div className="action-row">
            <Button onClick={() => onConflict('resubmit')}>Review and resubmit</Button>
            <Button variant="secondary" onClick={() => setConfirmDiscard(true)}>
              Discard queued change
            </Button>
          </div>
          <ConfirmDialog
            open={confirmDiscard}
            title="Discard queued change?"
            message="This removes the unsent correction from this device. The council record stays as it is."
            confirmLabel="Discard change"
            onCancel={() => setConfirmDiscard(false)}
            onConfirm={() => {
              setConfirmDiscard(false);
              onConflict('discard');
            }}
          />
        </>
      ) : null}
    </article>
  );
}

export function ConflictDiff({ item }: { item: QueueItem }) {
  const { state } = useDemo();
  const record = item.recordId ? state.data.records.find((entry) => entry.id === item.recordId) : null;
  if (!record) return <p>The current council record is unavailable.</p>;
  const changed = changedConflictFields(buildConflictFields(item, record));
  return (
    <div className="conflict-diff">
      <h4>Queued change and current council record</h4>
      {changed.length ? (
        changed.map(({ label, key, queued, current }) => (
          <div className="conflict-row" key={key}>
            <strong>{label}</strong>
            <div>
              <span>Queued</span>
              <p>{queued || 'Not provided'}</p>
            </div>
            <div>
              <span>Current record</span>
              <p>{current || 'Not provided'}</p>
            </div>
          </div>
        ))
      ) : (
        <p>The record’s displayed details match. Review still updates against its current version.</p>
      )}
    </div>
  );
}
