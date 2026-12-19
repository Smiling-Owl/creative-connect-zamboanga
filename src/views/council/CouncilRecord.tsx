import { useRef, useState } from 'react';
import { Link, useParams } from 'react-router';
import { PublicProfileCard } from '../../components/PublicProfileCard';
import { Button, Notice, StatusBadge } from '../../components/ui';
import { APPLICATION_LABEL } from '../../labels';
import {
  approveApplication,
  declineApplication,
  requestChanges,
  requestPublicContentChanges,
  resolveDuplicate,
  resolveUpdate,
  startReview,
} from '../../domain/application';
import { resolveCase } from '../../domain/cases';
import { projectPublicIntake } from '../../domain/publicProfile';
import { approvePublicContent, listingStatus } from '../../domain/visibility';
import { useDemo } from '../../state/store';
import { caseLabel } from './caseLabel';

export function CouncilRecord() {
  const { recordId = '' } = useParams();
  const { state, run } = useDemo();
  const record = state.data.records.find((item) => item.id === recordId);
  const [message, setMessage] = useState('');
  const [reason, setReason] = useState('');
  const reasonInput = useRef<HTMLTextAreaElement | null>(null);
  const [publicDecision, setPublicDecision] = useState<'approve' | 'changes' | 'not_reviewed'>('approve');
  const [duplicateReason, setDuplicateReason] = useState('');
  const [caseResolutions, setCaseResolutions] = useState<Record<string, string>>({});
  const [reopenCases, setReopenCases] = useState<Record<string, boolean>>({});
  const linked = record?.application.duplicate?.status === 'linked';
  if (!record)
    return (
      <section className="public-card">
        <h2>Record not found</h2>
        <Link to="/council">Return to council queue</Link>
      </section>
    );
  const perform = (fn: Parameters<typeof run>[0]) => {
    const result = run(fn);
    setMessage(result.ok ? 'Decision saved in the demo record.' : result.message);
    if (result.ok) setReason('');
  };
  const candidate = record.application.duplicate
    ? state.data.records.find((item) => item.id === record.application.duplicate?.candidateRecordId)
    : null;
  const timeline = state.data.audit
    .filter((event) => event.entityId === record.id)
    .slice()
    .reverse();
  const openCases = state.data.cases.filter((item) => item.recordId === record.id && item.state === 'open');
  const listedPreview = projectPublicIntake(record.id, record.intake, record.lastConfirmed);
  return (
    <div className="public-stack">
      <section className="public-card">
        <Link to="/council">← Council queue</Link>
        <p>
          <StatusBadge
            label={APPLICATION_LABEL[record.application.state].label}
            tone={APPLICATION_LABEL[record.application.state].tone}
          />
        </p>
        <h2>
          {record.intake.displayName} · {record.application.reference}
        </h2>
        <p>
          Record version {record.application.version} ·{' '}
          {record.source.mode === 'assisted' ? 'Coordinator-assisted' : 'Self-service'} · received{' '}
          {record.application.receivedAt.slice(0, 10)}
        </p>
        {record.application.reason ? (
          <Notice tone="warning" title="Current council reason">
            <p>{record.application.reason}</p>
          </Notice>
        ) : null}
        {linked ? (
          <Notice tone="warning" title="Linked record">
            <p>
              This alias retains its account, referrals, and history separately. It cannot be newly verified or listed.
            </p>
          </Notice>
        ) : null}
      </section>
      <section className="public-card">
        <h2>Application details · council only</h2>
        <dl className="compact-readback">
          <dt>Name for council record</dt>
          <dd>{record.intake.name}</dd>
          <dt>Display name</dt>
          <dd>{record.intake.displayName}</dd>
          <dt>Domain, sub-sector, and practice</dt>
          <dd>
            {record.intake.domain} · {record.intake.subsector} · {record.intake.practice}
          </dd>
          <dt>Skills</dt>
          <dd>{record.intake.skills.join(', ')}</dd>
          <dt>General location</dt>
          <dd>{record.intake.area}</dd>
          <dt>Support interests</dt>
          <dd>{record.intake.interests.join(', ') || 'None selected'}</dd>
          <dt>Follow-up arrangement</dt>
          <dd>
            {record.intake.followUp.kind === 'coordinator_mediated'
              ? `Coordinator-mediated: ${record.intake.followUp.coordinatorId}`
              : `Own channel: ${record.intake.followUp.channelLabel}`}
          </dd>
          <dt>Acknowledged information notice</dt>
          <dd>{record.intake.acknowledged ? 'Yes' : 'No'}</dd>
          <dt>Listing choice</dt>
          <dd>{record.optedIn ? 'Opted in' : 'Opted out'}</dd>
        </dl>
        <h3>Work evidence</h3>
        <ul>
          {record.intake.evidence.map((item) => (
            <li key={item.id}>
              {item.kind.replaceAll('_', ' ')} · {item.text} ·{' '}
              {item.publicApproved ? 'Creator marked for public display' : 'Private to council'}
            </li>
          ))}
        </ul>
        <p>
          <strong>Source:</strong> {record.source.mode} · {record.source.siteId ?? 'No site'} · captured{' '}
          {record.source.capturedOn}
        </p>
      </section>
      <section className="public-card">
        <h2>Public directory preview</h2>
        <p>This shows the profile details that could appear in the directory. Private work examples are left out.</p>
        <PublicProfileCard profile={listedPreview} eyebrow="Council review preview" draftPreview />
      </section>
      {candidate ? (
        <section className="public-card">
          <h2>Possible duplicate comparison</h2>
          <div className="comparison-grid">
            <div>
              <h3>This record</h3>
              <p>
                {record.intake.displayName} · {record.intake.area}
              </p>
              <p>{record.intake.practice}</p>
              <p>Reference {record.application.reference}</p>
            </div>
            <div>
              <h3>Possible match · separate record</h3>
              <p>
                {candidate.intake.displayName} · {candidate.intake.area}
              </p>
              <p>{candidate.intake.practice}</p>
              <p>Reference {candidate.application.reference}</p>
            </div>
          </div>
          <p>{record.application.duplicate?.reason ?? 'Review both records before deciding.'}</p>
          {record.application.duplicate?.status === 'open' ? (
            <>
              <label className="field-inline">
                Reason for linking or keeping separate
                <textarea
                  value={duplicateReason}
                  onChange={(event) => setDuplicateReason(event.target.value)}
                  rows={3}
                />
              </label>
              <div className="action-row">
                <Button
                  disabled={!duplicateReason.trim()}
                  variant="secondary"
                  onClick={() =>
                    perform((data, ctx) =>
                      resolveDuplicate(data, ctx, { recordId, decision: 'not_duplicate', reason: duplicateReason }),
                    )
                  }
                >
                  Not a duplicate
                </Button>
                <Button
                  disabled={!duplicateReason.trim()}
                  variant="secondary"
                  onClick={() =>
                    perform((data, ctx) =>
                      resolveDuplicate(data, ctx, { recordId, decision: 'linked', reason: duplicateReason }),
                    )
                  }
                >
                  Link to existing record
                </Button>
              </div>
            </>
          ) : (
            <p>Decision recorded: {record.application.duplicate?.status}.</p>
          )}
        </section>
      ) : null}
      {candidate && record.application.duplicate?.status === 'linked' ? (
        <section className="public-card">
          <h2>Linked record history · read only</h2>
          <p>{candidate.application.reference} remains separate; referrals and history are not moved or merged.</p>
          <ul>
            {state.data.audit
              .filter((event) => event.entityId === candidate.id)
              .slice(-6)
              .reverse()
              .map((event) => (
                <li key={event.id}>
                  {event.at.slice(0, 10)} · {event.action}
                  {event.reason ? ` · ${event.reason}` : ''}
                </li>
              ))}
          </ul>
          <h3>Separate referrals</h3>
          <ul>
            {state.data.referrals
              .filter((item) => item.recordId === candidate.id)
              .map((item) => (
                <li key={item.id}>
                  {item.id} · {item.state}
                </li>
              ))}
          </ul>
        </section>
      ) : null}
      {record.application.duplicate?.status !== 'linked' &&
      state.data.records.some(
        (alias) =>
          alias.application.duplicate?.status === 'linked' &&
          alias.application.duplicate.candidateRecordId === record.id,
      ) ? (
        <section className="public-card">
          <h2>Linked record history · read only</h2>
          {state.data.records
            .filter(
              (alias) =>
                alias.application.duplicate?.status === 'linked' &&
                alias.application.duplicate.candidateRecordId === record.id,
            )
            .map((alias) => (
              <article key={alias.id}>
                <h3>
                  {alias.application.reference} · {alias.intake.displayName}
                </h3>
                <p>This linked alias stays separate; its referrals and history are not merged.</p>
                <ul>
                  {state.data.audit
                    .filter((event) => event.entityId === alias.id)
                    .slice(-6)
                    .reverse()
                    .map((event) => (
                      <li key={event.id}>
                        {event.at.slice(0, 10)} · {event.action}
                        {event.reason ? ` · ${event.reason}` : ''}
                      </li>
                    ))}
                </ul>
                <h4>Separate referrals</h4>
                <ul>
                  {state.data.referrals
                    .filter((item) => item.recordId === alias.id)
                    .map((item) => (
                      <li key={item.id}>
                        {item.id} · {item.state}
                      </li>
                    ))}
                </ul>
              </article>
            ))}
        </section>
      ) : null}
      {!linked ? (
        <section className="public-card">
          <h2>Review actions</h2>
          {record.application.state === 'received' ? (
            <Button onClick={() => perform((data, ctx) => startReview(data, ctx, recordId))}>Start review</Button>
          ) : null}
          {record.application.state === 'under_review' ? (
            <>
              <label className="field-inline">
                Council reason for changes or decline
                <textarea
                  ref={reasonInput}
                  rows={3}
                  value={reason}
                  onChange={(event) => setReason(event.target.value)}
                />
              </label>
              <fieldset>
                <legend>Public content decision</legend>
                <label>
                  <input
                    type="radio"
                    checked={publicDecision === 'approve'}
                    onChange={() => setPublicDecision('approve')}
                  />{' '}
                  Approve current public content
                </label>
                <label>
                  <input
                    type="radio"
                    checked={publicDecision === 'changes'}
                    onChange={() => setPublicDecision('changes')}
                  />{' '}
                  Membership approved, public changes needed
                </label>
                <label>
                  <input
                    type="radio"
                    checked={publicDecision === 'not_reviewed'}
                    onChange={() => setPublicDecision('not_reviewed')}
                  />{' '}
                  Membership approved, public content not reviewed
                </label>
              </fieldset>
              {publicDecision === 'changes' ? (
                <p>The reason above will be saved as the public-content change request.</p>
              ) : null}
              <div className="action-row">
                <Button
                  disabled={record.application.duplicate?.status === 'open'}
                  onClick={() => {
                    if (publicDecision === 'changes' && !reason.trim()) {
                      setMessage('Add a reason for the public profile changes.');
                      reasonInput.current?.focus();
                      return;
                    }
                    perform((data, ctx) =>
                      approveApplication(data, ctx, {
                        recordId,
                        approvePublicContent: publicDecision === 'approve',
                        ...(publicDecision === 'changes' ? { publicChangesReason: reason } : {}),
                      }),
                    );
                  }}
                >
                  Approve membership
                </Button>
                <Button
                  variant="secondary"
                  onClick={() => {
                    if (!reason.trim()) {
                      setMessage('Add a reason before requesting changes.');
                      reasonInput.current?.focus();
                      return;
                    }
                    perform((data, ctx) => requestChanges(data, ctx, { recordId, reason }));
                  }}
                >
                  Request changes
                </Button>
                <Button
                  variant="danger"
                  onClick={() => {
                    if (!reason.trim()) {
                      setMessage('Add a reason before declining.');
                      reasonInput.current?.focus();
                      return;
                    }
                    perform((data, ctx) => declineApplication(data, ctx, { recordId, reason }));
                  }}
                >
                  Decline
                </Button>
              </div>
              {record.application.duplicate?.status === 'open' ? (
                <p>Resolve the possible duplicate before approval.</p>
              ) : null}
            </>
          ) : null}
          {record.application.state === 'verified' && record.application.updatePending ? (
            <>
              <p>
                {record.application.updateReason
                  ? `Changes needed: ${record.application.updateReason}`
                  : 'A profile update is waiting for council review.'}
              </p>
              <label className="field-inline">
                If requesting more changes, explain what is needed
                <textarea
                  ref={reasonInput}
                  rows={2}
                  value={reason}
                  onChange={(event) => setReason(event.target.value)}
                />
              </label>
              <div className="action-row">
                <Button
                  onClick={() => perform((data, ctx) => resolveUpdate(data, ctx, { recordId, decision: 'approve' }))}
                >
                  Approve profile update
                </Button>
                <Button
                  variant="secondary"
                  onClick={() => {
                    if (!reason.trim()) {
                      setMessage('Add a reason before requesting profile changes.');
                      reasonInput.current?.focus();
                      return;
                    }
                    perform((data, ctx) => resolveUpdate(data, ctx, { recordId, decision: 'request_changes', reason }));
                  }}
                >
                  Request profile changes
                </Button>
              </div>
            </>
          ) : null}
        </section>
      ) : null}
      {record.application.state === 'verified' &&
      !record.application.updatePending &&
      record.optedIn &&
      listingStatus(record) === 'pending_review' ? (
        <section className="public-card">
          <h2>Public content review</h2>
          <p>
            Membership is verified. Review the details shown in the preview. Approve them for the directory or explain
            what the creative should change.
          </p>
          <label className="field-inline">
            Reason for requested public changes
            <textarea ref={reasonInput} rows={2} value={reason} onChange={(event) => setReason(event.target.value)} />
          </label>
          <div className="action-row">
            <Button onClick={() => perform((data, ctx) => approvePublicContent(data, ctx, recordId))}>
              Approve public content
            </Button>
            <Button
              variant="secondary"
              onClick={() => {
                if (!reason.trim()) {
                  setMessage('Add a reason before requesting public changes.');
                  reasonInput.current?.focus();
                  return;
                }
                perform((data, ctx) => requestPublicContentChanges(data, ctx, { recordId, reason }));
              }}
            >
              Request public changes
            </Button>
          </div>
        </section>
      ) : null}
      {openCases.length ? (
        <section className="public-card">
          <h2>Open cases</h2>
          {openCases.map((item) => (
            <article key={item.id}>
              <h3>{caseLabel(item.kind)}</h3>
              <p>Request: {item.reason}</p>
              {item.kind === 'outcome_correction' ? (
                <p>
                  <Link
                    to={`/council/referrals/${state.data.referrals.find((referral) => referral.id === item.referralId)?.opportunityId ?? ''}`}
                  >
                    Choose a correction or keep the current outcome in the referral tracker
                  </Link>
                </p>
              ) : (
                <>
                  {item.kind === 'human_review' ? (
                    <label>
                      <input
                        type="checkbox"
                        checked={reopenCases[item.id] ?? false}
                        onChange={(event) =>
                          setReopenCases((previous) => ({ ...previous, [item.id]: event.target.checked }))
                        }
                      />{' '}
                      Reopen council review
                    </label>
                  ) : null}
                  <label className="field-inline">
                    Resolution note
                    <textarea
                      rows={2}
                      value={caseResolutions[item.id] ?? ''}
                      onChange={(event) =>
                        setCaseResolutions((previous) => ({ ...previous, [item.id]: event.target.value }))
                      }
                    />
                  </label>
                  <Button
                    disabled={!(caseResolutions[item.id] ?? '').trim()}
                    onClick={() =>
                      perform((data, ctx) =>
                        resolveCase(data, ctx, {
                          caseId: item.id,
                          resolution: caseResolutions[item.id] ?? '',
                          reopen: reopenCases[item.id] ?? false,
                        }),
                      )
                    }
                  >
                    {item.kind === 'human_review' && reopenCases[item.id] ? 'Reopen review' : 'Resolve case'}
                  </Button>
                </>
              )}
            </article>
          ))}
        </section>
      ) : null}
      <section className="public-card">
        <h2>Review history</h2>
        {timeline.length ? (
          <ol className="timeline-list">
            {timeline.map((event) => (
              <li key={event.id}>
                <strong>{event.action.replaceAll('_', ' ')}</strong>
                <span>{event.at.slice(0, 10)}</span>
                {event.reason ? <p>{event.reason}</p> : null}
              </li>
            ))}
          </ol>
        ) : (
          <p>No review history yet.</p>
        )}
      </section>
      {message ? <p role="status">{message}</p> : null}
    </div>
  );
}
