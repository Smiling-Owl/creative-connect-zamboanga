import { useMemo, useState } from 'react';
import { Link, useSearchParams } from 'react-router';
import { Button, StatusBadge } from '../../components/ui';
import { APPLICATION_LABEL, linkedDuplicateNote, UPDATE_PENDING_LABEL } from '../../labels';
import { councilCases, councilQueue, isOverdue, latestReceiptAt, linkedDuplicateCount } from '../../domain/selectors';
import { demoTime, useDemo } from '../../state/store';
import { CouncilOverviewPanel } from './CouncilOverviewPanel';
import { caseLabel } from './caseLabel';

export function CouncilQueue() {
  const { state } = useDemo();
  const [params, setParams] = useSearchParams();
  const raw = params.get('tab') ?? 'new';
  const tab: QueueTab = TABS.some((item) => item.id === raw) ? (raw as QueueTab) : 'new';
  const [query, setQuery] = useState('');
  const records = councilQueue(state.data, tab);
  const cases = councilCases(state.data).filter((item) => item.state === 'open');
  const filtered = useMemo(
    () =>
      records.filter((record) => {
        const haystack = [
          record.application.reference,
          record.intake.displayName,
          record.intake.name,
          record.source.mode,
          record.siteId ?? '',
        ]
          .join(' ')
          .toLowerCase();
        return haystack.includes(query.trim().toLowerCase());
      }),
    [records, query],
  );
  return (
    <div className="public-stack">
      <CouncilOverviewPanel />
      <section className="public-card">
        <p>
          Only records received by the council appear here. Local drafts and coordinator queues are not council
          submissions.
        </p>
        <nav aria-label="Council record queues" className="action-row">
          {TABS.map((item) => (
            <Button
              key={item.id}
              variant={tab === item.id ? 'primary' : 'secondary'}
              aria-pressed={tab === item.id}
              onClick={() => setParams(item.id === 'new' ? {} : { tab: item.id })}
            >
              {item.label}
            </Button>
          ))}
        </nav>
        <label className="field-inline">
          Search reference, display name, or intake source
          <input value={query} onChange={(event) => setQuery(event.target.value)} />
        </label>
        {tab === 'records' ? <p className="muted">{linkedDuplicateNote(linkedDuplicateCount(state.data))}</p> : null}
      </section>
      {tab === 'cases' ? (
        <section className="public-card">
          <h2>Open cases</h2>
          {cases.length ? (
            <ul className="record-list">
              {cases.map((item) => {
                const record = state.data.records.find((entry) => entry.id === item.recordId);
                const referral = item.referralId
                  ? state.data.referrals.find((entry) => entry.id === item.referralId)
                  : null;
                return (
                  <li key={item.id}>
                    <strong>{caseLabel(item.kind)}</strong> · {record?.intake.displayName} ·{' '}
                    {record?.application.reference}
                    <p>{item.reason}</p>
                    {item.kind === 'outcome_correction' && referral ? (
                      <Link to={`/council/referrals/${referral.opportunityId}`}>Review outcome request</Link>
                    ) : (
                      <Link to={`/council/applications/${item.recordId}`}>Open record and case</Link>
                    )}
                  </li>
                );
              })}
            </ul>
          ) : (
            <p>No open cases.</p>
          )}
        </section>
      ) : (
        <section className="public-card">
          <h2>
            {TABS.find((item) => item.id === tab)?.label} · {filtered.length}
          </h2>
          {filtered.length ? (
            <ul className="record-list">
              {filtered.map((record) => {
                const age = Math.max(
                  0,
                  Math.floor(
                    (Date.parse(demoTime(state.clock)) - Date.parse(latestReceiptAt(state.data, record))) / 86_400_000,
                  ),
                );
                return (
                  <li key={record.id}>
                    <Link to={`/council/applications/${record.id}`}>
                      <strong>{record.application.reference}</strong> · {record.intake.displayName}
                    </Link>
                    <p>
                      {APPLICATION_LABEL[record.application.state].label} · {age} demo days since latest receipt ·{' '}
                      {record.source.mode === 'assisted' ? 'Coordinator-assisted' : 'Self-service'}
                      {record.source.siteId
                        ? ` · ${state.data.sites.find((site) => site.id === record.source.siteId)?.name ?? record.source.siteId}`
                        : ''}
                      {record.application.version > 1 ? ` · Version ${record.application.version}` : ''}
                      {isOverdue(state.data, record, demoTime(state.clock))
                        ? ' · Overdue review (5-day demo assumption)'
                        : ''}
                    </p>
                    {record.application.duplicate?.status === 'open' ? (
                      <StatusBadge label="Possible duplicate" tone="warning" />
                    ) : null}
                    {record.application.updatePending ? (
                      <StatusBadge label={UPDATE_PENDING_LABEL.label} tone="warning" />
                    ) : null}
                  </li>
                );
              })}
            </ul>
          ) : (
            <p>No received records match this queue.</p>
          )}
        </section>
      )}
    </div>
  );
}

type QueueTab = 'new' | 'resubmitted' | 'under_review' | 'cases' | 'records';
const TABS: { id: QueueTab; label: string }[] = [
  { id: 'new', label: 'New' },
  { id: 'resubmitted', label: 'Resubmitted' },
  { id: 'under_review', label: 'Under review' },
  { id: 'cases', label: 'Cases' },
  { id: 'records', label: 'Record search' },
];
