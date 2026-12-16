import { useState } from 'react';
import { Link } from 'react-router';
import { NotificationList } from '../../components/NotificationList';
import { Button, Notice, StatusBadge } from '../../components/ui';
import { APPLICATION_LABEL, LISTING_LABEL, UPDATE_PENDING_LABEL } from '../../labels';
import { openCase } from '../../domain/cases';
import { creativeNextAction, creativeView, noticesFor } from '../../domain/selectors';
import { useDemo } from '../../state/store';

export function CreativeHome() {
  const { state, actor, run } = useDemo();
  const view = creativeView(state.data, actor.id);
  const [reason, setReason] = useState('');
  const [message, setMessage] = useState('');
  const [requesting, setRequesting] = useState(false);
  const record = view.record;
  const noticeList = noticesFor(state.data, actor);
  const next = creativeNextAction(view);
  const correction = record?.application.state === 'changes_requested';
  const openHumanReview = record
    ? state.data.cases.find(
        (item) => item.recordId === record.id && item.kind === 'human_review' && item.state === 'open',
      )
    : null;

  if (!record)
    return (
      <div className="public-stack">
        <section className="public-card">
          <h2>Your application</h2>
          <p>No application has been received by the council.</p>
          {view.drafts.length ? <p>Your draft is saved on this device.</p> : null}
          <Link className="btn btn-primary" to="/apply">
            Continue registration
          </Link>
        </section>
      </div>
    );
  const label = APPLICATION_LABEL[record.application.state];
  const timeline = state.data.audit
    .filter((event) => event.entityId === record.id)
    .slice(-8)
    .reverse();
  const events: Record<string, string> = {
    received: 'Application received by the council',
    review_started: 'Council review started',
    changes_requested: 'The council requested changes',
    declined: 'The council recorded a decision',
    verified: 'Membership checks completed',
    resubmitted: 'Corrected information received',
    listing_choice_changed: 'Public directory choice updated',
  };
  const submitReviewRequest = () => {
    const result = run((data, ctx) => openCase(data, ctx, { kind: 'human_review', recordId: record.id, reason }));
    setMessage(result.ok ? 'Your request is waiting for the council.' : result.message);
    if (result.ok) {
      setReason('');
      setRequesting(false);
    }
  };
  return (
    <div className="public-stack">
      <section className="public-card">
        <p>
          <StatusBadge label={label.label} tone={label.tone} />
        </p>
        <h2>{next.title}</h2>
        <p>{next.detail}</p>
        {correction ? (
          <p>
            <strong>Reason from the council:</strong> {record.application.reason}
          </p>
        ) : null}
        <p>
          Reference <strong>{record.application.reference}</strong>
        </p>
        {correction ? (
          <Link className="btn btn-primary" to={`/apply?recordId=${encodeURIComponent(record.id)}`}>
            Correct and resubmit
          </Link>
        ) : next.to !== '/me' ? (
          <Link className="btn btn-primary" to={next.to}>
            Open next step
          </Link>
        ) : null}
        {record.application.state === 'verified' && view.listing ? (
          <p>
            <StatusBadge label={LISTING_LABEL[view.listing].label} tone={LISTING_LABEL[view.listing].tone} />
          </p>
        ) : null}
        {record.application.updatePending ? (
          <p>
            <StatusBadge label={UPDATE_PENDING_LABEL.label} tone={UPDATE_PENDING_LABEL.tone} />
          </p>
        ) : null}
      </section>
      {record.application.state === 'declined' ? (
        <section className="public-card">
          <h2>Request a human review</h2>
          {openHumanReview ? (
            <Notice tone="info">Your request is waiting for the council: {openHumanReview.reason}</Notice>
          ) : requesting ? (
            <>
              <label className="field-inline">
                Why should a person review this decision?
                <textarea rows={3} value={reason} onChange={(e) => setReason(e.target.value)} />
              </label>
              <div className="action-row">
                <Button variant="secondary" onClick={() => setRequesting(false)}>
                  Cancel
                </Button>
                <Button disabled={!reason.trim()} onClick={submitReviewRequest}>
                  Send human-review request
                </Button>
              </div>
            </>
          ) : (
            <>
              <p>You can ask for a person to review the decision. Add a short reason.</p>
              <Button variant="secondary" onClick={() => setRequesting(true)}>
                Request a human review
              </Button>
            </>
          )}
        </section>
      ) : null}
      <section className="public-card">
        <h2>Application timeline</h2>
        {timeline.length ? (
          <ol className="timeline-list">
            {timeline.map((event) => (
              <li key={event.id}>
                <strong>{events[event.action] ?? 'Application updated'}</strong>
                <span>{event.at.slice(0, 10)}</span>
                {event.reason ? <p>{event.reason}</p> : null}
              </li>
            ))}
          </ol>
        ) : (
          <p>No timeline events are available.</p>
        )}
      </section>
      <section className="public-card">
        <h2>Need help?</h2>
        <p>In-app examples are for this demo only. No text or email is sent.</p>
        <Link to="/access?mode=help">Get assistance with registration</Link>
      </section>
      <NotificationList notices={noticeList} />
      {message ? <p role="status">{message}</p> : null}
    </div>
  );
}
