import { describe, expect, it } from 'vitest';
import { validateOpportunity, type OpportunityInput } from '../../domain/opportunity';
import { opportunityFieldTarget } from './opportunityEditorHelpers';

const VALID: OpportunityInput = {
  title: 'Demo clinic',
  type: 'clinic',
  provider: 'Fictional provider',
  description: 'Description',
  eligibility: 'Adults',
  costLabel: 'Free',
  capacity: 5,
  dateLabel: 'Demo date',
  deadline: '2026-12-31',
  locationMode: 'Demo site',
  ownerId: 'Council team (fictional)',
  nextStep: 'Register interest',
  contactRoute: 'Council contact route (placeholder).',
};

describe('opportunityFieldTarget', () => {
  it('maps every validation problem to its form control', () => {
    const cases: Array<[Partial<OpportunityInput>, string]> = [
      [{ title: '' }, 'opp-title'],
      [{ provider: '' }, 'opp-provider'],
      [{ description: '' }, 'opp-description'],
      [{ costLabel: '' }, 'opp-cost'],
      [{ ownerId: '' }, 'opp-owner'],
      [{ capacity: 0 }, 'opp-capacity'],
      [{ deadline: '' }, 'opp-deadline'],
      [{ dateLabel: '' }, 'opp-date'],
      [{ locationMode: '' }, 'opp-location'],
      [{ eligibility: '' }, 'opp-eligibility'],
      [{ nextStep: '' }, 'opp-next-step'],
      [{ contactRoute: '' }, 'opp-contact'],
    ];
    for (const [patch, target] of cases) {
      const problem = validateOpportunity({ ...VALID, ...patch });
      expect(problem).not.toBeNull();
      expect(opportunityFieldTarget(problem!)).toBe(target);
    }
  });

  it('falls back to the contact control for an unknown message', () => {
    expect(opportunityFieldTarget('Something unexpected happened.')).toBe('opp-contact');
  });
});
