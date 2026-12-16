import type { ReactNode } from 'react';
import { CreativeHome } from './CreativeHome';
import { IntakeForm } from './IntakeForm';
import { IntakeReview } from './IntakeReview';

export function IntakeView({ id }: { id: 'R01' | 'R02' | 'C01' }): ReactNode {
  if (id === 'C01') return <CreativeHome />;
  if (id === 'R02') return <IntakeReview />;
  return <IntakeForm />;
}
