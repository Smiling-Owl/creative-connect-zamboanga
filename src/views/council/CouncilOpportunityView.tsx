import type { ReactNode } from 'react';
import { useParams } from 'react-router';
import { useDemo } from '../../state/store';
import { OpportunityEditor } from './OpportunityEditor';
import { OpportunityManagement } from './OpportunityManagement';
import { ReferralTracker } from './ReferralTracker';

type ViewId = 'M03' | 'M04' | 'M05';

export function CouncilOpportunityView({ id }: { id: ViewId }): ReactNode {
  const { opportunityId = '' } = useParams();
  const { actor } = useDemo();
  if (id === 'M03') return <OpportunityManagement />;
  if (id === 'M04') return <OpportunityEditor key={`${actor.id}:${opportunityId}`} opportunityId={opportunityId} />;
  return <ReferralTracker key={`${actor.id}:${opportunityId}`} opportunityId={opportunityId} />;
}
