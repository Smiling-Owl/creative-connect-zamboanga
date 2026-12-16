import type { ReactNode } from 'react';
import { Welcome } from './WelcomeView';
import { Directory } from './DirectoryView';
import { PublicProfileView } from './PublicProfileView';
import { Opportunities } from './OpportunitiesView';
import { OpportunityPage } from './OpportunitiesView';
import { Guidance } from './GuidanceView';
import { Access } from './AccessView';
import { Recovery } from './RecoveryView';

export function PublicView({ id }: { id: string }): ReactNode {
  switch (id) {
    case 'P01':
      return <Welcome />;
    case 'P02':
      return <Directory />;
    case 'P03':
      return <PublicProfileView />;
    case 'P04':
      return <Opportunities />;
    case 'P05':
      return <OpportunityPage />;
    case 'P06':
      return <Guidance />;
    case 'A01':
      return <Access />;
    case 'A02':
      return <Recovery />;
    default:
      return null;
  }
}
