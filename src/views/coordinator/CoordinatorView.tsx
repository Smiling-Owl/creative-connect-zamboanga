import type { ReactNode } from 'react';
import { useParams } from 'react-router';
import { useDemo } from '../../state/store';
import { AssistedRecord } from './AssistedRecord';
import { CoordinatorWorkspace } from './CoordinatorWorkspace';

export function CoordinatorView({ id }: { id: 'F01' | 'F02' }): ReactNode {
  const { actor } = useDemo();
  const { recordId = '' } = useParams();
  return id === 'F01' ? <CoordinatorWorkspace /> : <AssistedRecord key={`${actor.id}:${recordId}`} />;
}
