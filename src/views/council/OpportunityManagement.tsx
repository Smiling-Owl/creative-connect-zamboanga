import { Link } from 'react-router';
import { opportunityCapacity, opportunityReferralCounts } from '../../domain/selectors';
import { OPPORTUNITY_LABEL, REFERRAL_LABEL } from '../../labels';
import type { ReferralState } from '../../domain/types';
import { useDemo } from '../../state/store';

export function OpportunityManagement() {
  const { state } = useDemo();
  const groups = (['draft', 'published', 'closed', 'cancelled'] as const).map((status) => ({
    status,
    entries: state.data.opportunities.filter((item) => item.state === status),
  }));
  return (
    <div className="public-stack">
      <section className="public-card">
        <p>
          Manage fictional opportunities and record each referral step. This screen does not contact providers or send
          messages.
        </p>
        <Link className="btn btn-primary" to="/council/opportunities/new/edit">
          New opportunity
        </Link>
      </section>
      {groups.map(({ status, entries }) => (
        <section className="public-card" key={status}>
          <h2>
            {OPPORTUNITY_LABEL[status].label} · {entries.length}
          </h2>
          {entries.length ? (
            <ul className="record-list">
              {entries.map((item) => {
                const capacity = opportunityCapacity(state.data, item.id)!;
                const counts = opportunityReferralCounts(state.data, item.id);
                return (
                  <li key={item.id}>
                    <Link to={`/council/opportunities/${item.id}/edit`}>
                      <strong>{item.title}</strong>
                    </Link>
                    <p>
                      {item.type} · {item.provider} · {capacity.used} of {capacity.capacity} places in use
                    </p>
                    <p>
                      {(Object.entries(counts) as [ReferralState, number][])
                        .filter(([, count]) => count)
                        .map(([stateKey, count]) => `${REFERRAL_LABEL[stateKey].label}: ${count}`)
                        .join(' · ') || 'No referrals'}
                    </p>
                    <div className="action-row">
                      <Link to={`/council/opportunities/${item.id}/edit`}>Edit and preview</Link>
                      <Link to={`/council/referrals/${item.id}`}>Open referral roster</Link>
                    </div>
                  </li>
                );
              })}
            </ul>
          ) : (
            <p>No opportunities in this group.</p>
          )}
        </section>
      ))}
    </div>
  );
}
