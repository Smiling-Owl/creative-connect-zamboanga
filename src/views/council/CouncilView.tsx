import type { ReactNode } from 'react';
import { CouncilQueue } from './CouncilQueue';
import { CouncilRecord } from './CouncilRecord';

export function CouncilView({ id }: { id: 'M01' | 'M02' }): ReactNode {
  return id === 'M01' ? <CouncilQueue /> : <CouncilRecord />;
}
