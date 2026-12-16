import type { CaseKind } from '../../domain/types';

export function caseLabel(kind: CaseKind): string {
  return ({ human_review: 'Human review', profile_correction: 'Profile correction', withdrawal: 'Withdrawal', outcome_correction: 'Outcome correction' } as Record<CaseKind, string>)[kind];
}
