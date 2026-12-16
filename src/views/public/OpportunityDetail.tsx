import type { Opportunity } from '../../domain/types';

export function opportunityAvailability(opportunity: Opportunity, remaining: number, at: string): string {
  if (opportunity.state === 'closed' || opportunity.state === 'cancelled')
    return `No new interest — ${opportunity.state}`;
  if (at.slice(0, 10) > opportunity.deadline) return `No new interest — deadline passed ${opportunity.deadline}`;
  return remaining ? `${remaining} places showing as available` : 'Full';
}

export function OpportunityDetail({
  opportunity,
  remaining,
  at,
  draftPreview = false,
}: {
  opportunity: Opportunity;
  remaining: number;
  at: string;
  draftPreview?: boolean;
}) {
  const availability = draftPreview ? 'Not yet published' : opportunityAvailability(opportunity, remaining, at);
  return (
    <>
      <p>{opportunity.description}</p>
      <dl className="detail-list">
        <dt>Provider</dt>
        <dd>{opportunity.provider}</dd>
        <dt>Who can take part</dt>
        <dd>{opportunity.eligibility}</dd>
        <dt>Cost</dt>
        <dd>{opportunity.costLabel}</dd>
        <dt>Capacity</dt>
        <dd>
          {opportunity.capacity} total · {Math.max(remaining, 0)} remaining
        </dd>
        <dt>Availability</dt>
        <dd>{availability}</dd>
        <dt>Date</dt>
        <dd>{opportunity.dateLabel}</dd>
        <dt>Deadline</dt>
        <dd>{opportunity.deadline}</dd>
        <dt>Location or format</dt>
        <dd>{opportunity.locationMode}</dd>
        <dt>Next step</dt>
        <dd>{opportunity.nextStep}</dd>
        <dt>Council contact route</dt>
        <dd>{opportunity.contactRoute}</dd>
        {opportunity.state === 'cancelled' && opportunity.cancelReason ? (
          <>
            <dt>Cancellation reason</dt>
            <dd>{opportunity.cancelReason}</dd>
          </>
        ) : null}
      </dl>
    </>
  );
}
