import { useState } from 'react';
import { Link, useParams } from 'react-router';
import { Button, Notice, StatusBadge } from '../../components/ui';
import { OPPORTUNITY_LABEL, REFERRAL_LABEL } from '../../labels';
import { opportunityCapacity } from '../../domain/selectors';
import { expressInterest } from '../../domain/referral';
import type { Opportunity } from '../../domain/types';
import { demoTime, useDemo } from '../../state/store';
import { OpportunityDetail, opportunityAvailability } from './OpportunityDetail';

export function Opportunities() {
  const { state } = useDemo();
  const [includeClosed, setIncludeClosed] = useState(false);
  const [type, setType] = useState('');
  const [availability, setAvailability] = useState('');
  const items = state.data.opportunities.filter((o) => {
    if (o.state !== 'published' && !(includeClosed && ['closed', 'cancelled'].includes(o.state))) return false;
    const remaining = opportunityCapacity(state.data, o.id)?.remaining ?? 0;
    return (
      (!type || o.type === type) &&
      (!availability ||
        (availability === 'available'
          ? o.state === 'published' && remaining > 0
          : o.state === 'published' && remaining === 0))
    );
  });
  return (
    <div className="public-stack">
      <section className="public-card">
        <div className="filter-grid">
          <label className="field-inline">
            Opportunity type
            <select value={type} onChange={(e) => setType(e.target.value)}>
              <option value="">All types</option>
              <option value="clinic">Clinic</option>
              <option value="workshop">Workshop</option>
              <option value="support">Support</option>
              <option value="other">Other</option>
            </select>
          </label>
          <label className="field-inline">
            Availability
            <select value={availability} onChange={(e) => setAvailability(e.target.value)}>
              <option value="">All availability</option>
              <option value="available">Places available</option>
              <option value="full">Full</option>
            </select>
          </label>
        </div>
        <label className="choice-row">
          <input type="checkbox" checked={includeClosed} onChange={(e) => setIncludeClosed(e.target.checked)} /> Show
          closed and cancelled opportunities
        </label>
      </section>
      {items.length ? (
        <ul className="card-list">
          {items.map((item) => (
            <OpportunityCard key={item.id} opportunity={item} />
          ))}
        </ul>
      ) : (
        <section className="public-card">
          <h2>No opportunities are currently listed</h2>
          <p>Check again later or ask the council about support.</p>
        </section>
      )}
    </div>
  );
}

export function OpportunityCard({ opportunity }: { opportunity: Opportunity }) {
  const { state } = useDemo();
  const capacity = opportunityCapacity(state.data, opportunity.id);
  const passed = opportunity.state === 'published' && demoTime(state.clock).slice(0, 10) > opportunity.deadline;
  const status = passed ? { label: 'Deadline passed', tone: 'neutral' as const } : OPPORTUNITY_LABEL[opportunity.state];
  const availability = opportunityAvailability(opportunity, capacity?.remaining ?? 0, demoTime(state.clock));
  return (
    <li className="public-card">
      <p>
        <StatusBadge label={status.label} tone={status.tone} /> · {opportunity.type}
      </p>
      <h2>
        <Link to={`/opportunities/${opportunity.id}`}>{opportunity.title}</Link>
      </h2>
      <p>{opportunity.eligibility}</p>
      <p>
        {availability} · Deadline {opportunity.deadline}
      </p>
    </li>
  );
}

export function OpportunityPage() {
  const { opportunityId = '' } = useParams();
  const { state, actor, run } = useDemo();
  const opportunity = state.data.opportunities.find((o) => o.id === opportunityId && o.state !== 'draft');
  const cap = opportunity ? opportunityCapacity(state.data, opportunity.id) : null;
  const ownRecord = state.data.records.find((r) => r.personId === actor.id);
  const referral =
    ownRecord && opportunity
      ? state.data.referrals.find((r) => r.recordId === ownRecord.id && r.opportunityId === opportunity.id)
      : null;
  const [message, setMessage] = useState('');
  if (!opportunity)
    return (
      <section className="public-card">
        <h2>This opportunity is unavailable</h2>
        <Link to="/opportunities">Browse opportunities</Link>
      </section>
    );
  const deadlinePassed = demoTime(state.clock).slice(0, 10) > opportunity.deadline;
  const open = opportunity.state === 'published' && !deadlinePassed && (cap?.remaining ?? 0) > 0;
  const statusLabel =
    opportunity.state === 'published' && deadlinePassed
      ? { label: 'Deadline passed', tone: 'neutral' as const }
      : OPPORTUNITY_LABEL[opportunity.state];
  return (
    <article className="public-card">
      <Link to="/opportunities">← All opportunities</Link>
      <p>
        <StatusBadge label={statusLabel.label} tone={statusLabel.tone} />
      </p>
      <h2>{opportunity.title}</h2>
      <OpportunityDetail opportunity={opportunity} remaining={cap?.remaining ?? 0} at={demoTime(state.clock)} />
      {referral ? (
        <Notice tone="info">
          <StatusBadge label={REFERRAL_LABEL[referral.state].label} tone={REFERRAL_LABEL[referral.state].tone} />
        </Notice>
      ) : !open ? (
        <Notice tone="warning">
          This opportunity is{' '}
          {deadlinePassed && opportunity.state === 'published'
            ? `past its ${opportunity.deadline} deadline`
            : opportunity.state === 'published'
              ? 'full'
              : opportunity.state}
          . It cannot accept new interest right now.
        </Notice>
      ) : actor.role === 'guest' ? (
        <div className="action-row">
          <Link
            className="btn btn-primary"
            to={`/access?mode=signup&returnTo=${encodeURIComponent(`/opportunities/${opportunity.id}`)}`}
          >
            Register to take part
          </Link>
          <Link
            className="btn btn-secondary"
            to={`/access?mode=help&returnTo=${encodeURIComponent(`/opportunities/${opportunity.id}`)}`}
          >
            Get help registering
          </Link>
        </div>
      ) : actor.role === 'creative' && ownRecord?.application.state === 'verified' ? (
        <Button
          onClick={() => {
            const result = run((d, ctx) =>
              expressInterest(d, ctx, { recordId: ownRecord.id, opportunityId: opportunity.id }),
            );
            setMessage(
              result.ok ? 'Your interest is recorded in this demo and is waiting for council review.' : result.message,
            );
          }}
        >
          Express interest
        </Button>
      ) : actor.role === 'creative' && ownRecord ? (
        <Notice tone="neutral">
          Your application is still in progress. <Link to="/me">View your application status</Link> to see what happens
          next.
        </Notice>
      ) : actor.role === 'creative' ? (
        <Notice tone="neutral">
          You can start registration before expressing interest. <Link to="/apply">Start registration</Link>.
        </Notice>
      ) : (
        <Notice tone="neutral">Ask a coordinator for help with registration.</Notice>
      )}
      {actor.role === 'creative' && !ownRecord ? (
        <p>
          <Link to="/apply">Continue your registration</Link>
        </p>
      ) : null}
      {message ? <p role="status">{message}</p> : null}
      <p>{'Council contact route: placeholder — no message is sent.'}</p>
    </article>
  );
}
