import { useState } from 'react';
import { Link } from 'react-router';
import { OpportunityDetail } from '../public/OpportunityDetail';
import { Button, StatusBadge } from '../../components/ui';
import {
  confirmPlace,
  inviteCreative,
  markNotSelected,
  offerReferral,
  OUTCOME_STATES,
  recordInstructions,
  recordOutcome,
  startReferralReview,
} from '../../domain/referral';
import { resolveCase } from '../../domain/cases';
import { opportunityCapacity, opportunityReferralRoster, verifiedReferralCandidates } from '../../domain/selectors';
import { isListed } from '../../domain/visibility';
import { OPPORTUNITY_LABEL, REFERRAL_LABEL } from '../../labels';
import type { Ctx, DomainData, OutcomeState, ReferralState, Result } from '../../domain/types';
import { demoTime, useDemo } from '../../state/store';

const REFERRAL_STATES: ReferralState[] = [
  'interest',
  'under_review',
  'offered',
  'not_selected',
  'accepted',
  'declined',
  'confirmed',
  'completed',
  'did_not_attend',
  'awaiting_follow_up',
  'cancelled',
];

export function ReferralTracker({ opportunityId }: { opportunityId: string }) {
  const { state, run } = useDemo();
  const opportunity = state.data.opportunities.find((item) => item.id === opportunityId);
  const [skill, setSkill] = useState('');
  const [interest, setInterest] = useState('');
  const [area, setArea] = useState('');
  const [domain, setDomain] = useState('');
  const [forms, setForms] = useState<
    Record<string, { reason: string; instructions: string; outcome: OutcomeState | '' }>
  >({});
  const [caseForms, setCaseForms] = useState<
    Record<string, { resolution: string; outcome: OutcomeState | 'keep' | '' }>
  >({});
  const [actionErrors, setActionErrors] = useState<Record<string, string>>({});
  const [feedback, setFeedback] = useState('');
  if (!opportunity)
    return (
      <section className="public-card">
        <h2>Select an opportunity</h2>
        <ul className="record-list">
          {state.data.opportunities.map((item) => (
            <li key={item.id}>
              <Link to={`/council/referrals/${item.id}`}>{item.title}</Link> · {OPPORTUNITY_LABEL[item.state].label}
            </li>
          ))}
        </ul>
      </section>
    );
  const cap = opportunityCapacity(state.data, opportunity.id)!;
  const roster = opportunityReferralRoster(state.data, opportunity.id);
  const candidates = verifiedReferralCandidates(state.data, opportunity.id).filter(
    ({ record }) =>
      (!skill || record.intake.skills.some((item) => item.toLowerCase().includes(skill.toLowerCase()))) &&
      (!interest || record.intake.interests.some((item) => item.toLowerCase().includes(interest.toLowerCase()))) &&
      (!area || record.intake.area === area) &&
      (!domain || record.intake.domain === domain),
  );
  const formFor = (id: string) => forms[id] ?? { reason: '', instructions: '', outcome: '' as const };
  const updateForm = (id: string, patch: Partial<ReturnType<typeof formFor>>) => {
    setForms((current) => ({ ...current, [id]: { ...formFor(id), ...patch } }));
    setActionErrors((current) => ({ ...current, [id]: '' }));
  };
  const caseFormFor = (id: string) => caseForms[id] ?? { resolution: '', outcome: '' as const };
  const updateCaseForm = (id: string, patch: Partial<ReturnType<typeof caseFormFor>>) =>
    setCaseForms((current) => ({ ...current, [id]: { ...caseFormFor(id), ...patch } }));
  const perform = (fn: Parameters<typeof run>[0], success: string) => {
    const result = run(fn);
    setFeedback(result.ok ? success : result.message);
  };
  const act = (
    referralId: string,
    action: 'review' | 'offer' | 'confirm' | 'instructions' | 'outcome' | 'not-selected',
  ) => {
    const form = formFor(referralId);
    if (action === 'not-selected' && !form.reason.trim()) {
      setActionErrors((current) => ({ ...current, [referralId]: 'Add a reason for not selecting this creative.' }));
      document.getElementById(`not-selected-${referralId}`)?.focus();
      return;
    }
    if (action === 'instructions' && !form.instructions.trim()) {
      setActionErrors((current) => ({ ...current, [referralId]: 'Add practical instructions before saving.' }));
      document.getElementById(`instructions-${referralId}`)?.focus();
      return;
    }
    if (action === 'outcome' && !OUTCOME_STATES.includes(form.outcome as OutcomeState)) {
      setActionErrors((current) => ({ ...current, [referralId]: 'Choose one of the listed support outcomes.' }));
      return;
    }
    const actions: Record<typeof action, (data: DomainData, ctx: Ctx) => Result> = {
      review: (data, ctx) => startReferralReview(data, ctx, referralId),
      offer: (data, ctx) => offerReferral(data, ctx, referralId),
      confirm: (data, ctx) => confirmPlace(data, ctx, { referralId, instructions: form.instructions }),
      instructions: (data, ctx) => recordInstructions(data, ctx, { referralId, instructions: form.instructions }),
      outcome: (data, ctx) => recordOutcome(data, ctx, { referralId, outcome: form.outcome as OutcomeState }),
      'not-selected': (data, ctx) => markNotSelected(data, ctx, { referralId, reason: form.reason }),
    };
    const result = run(actions[action]);
    setFeedback(
      result.ok
        ? {
            review: 'Review started.',
            offer: 'Offer recorded.',
            confirm: 'Place confirmed.',
            instructions: 'Practical instructions saved.',
            outcome: 'Outcome recorded.',
            'not-selected': 'Decision recorded.',
          }[action]
        : result.message,
    );
  };
  const auditFor = (referralId: string) =>
    state.data.audit
      .filter((event) => event.entityId === referralId)
      .slice()
      .reverse();
  const cases = state.data.cases.filter(
    (item) =>
      item.state === 'open' &&
      item.kind === 'outcome_correction' &&
      state.data.referrals.some(
        (referral) => referral.id === item.referralId && referral.opportunityId === opportunity.id,
      ),
  );
  return (
    <div className="public-stack">
      <p>
        <Link to="/council/referrals">← All referral opportunities</Link>
      </p>
      <section className="public-card">
        <h2>{opportunity.title}</h2>
        <StatusBadge
          label={OPPORTUNITY_LABEL[opportunity.state].label}
          tone={OPPORTUNITY_LABEL[opportunity.state].tone}
        />
        <p>
          {cap.used} of {cap.capacity} places allocated or still in use. This includes confirmed, completed,
          did-not-attend, and awaiting-follow-up referrals. {cap.remaining} remaining.
        </p>
        <OpportunityDetail opportunity={opportunity} remaining={cap.remaining} at={demoTime(state.clock)} />
      </section>
      <section className="public-card">
        <h2>Find verified creatives</h2>
        <p>Manual filters only. Private verified records are included. This list does not score or rank people.</p>
        <div className="filter-grid">
          <label className="field-inline">
            Skill
            <input value={skill} onChange={(event) => setSkill(event.target.value)} />
          </label>
          <label className="field-inline">
            Support interest
            <input value={interest} onChange={(event) => setInterest(event.target.value)} />
          </label>
          <label className="field-inline">
            General location
            <select value={area} onChange={(event) => setArea(event.target.value)}>
              <option value="">All locations</option>
              {[...new Set(state.data.records.map((item) => item.intake.area))]
                .filter(Boolean)
                .sort()
                .map((item) => (
                  <option key={item}>{item}</option>
                ))}
            </select>
          </label>
          <label className="field-inline">
            Creative domain
            <input value={domain} onChange={(event) => setDomain(event.target.value)} />
          </label>
        </div>
        {candidates.length ? (
          <ul className="record-list">
            {candidates.map(({ record, referral }) => (
              <li key={record.id}>
                <strong>{record.intake.displayName}</strong> · {record.intake.domain} · {record.intake.subsector} ·{' '}
                {record.intake.area}
                <p>
                  {record.intake.skills.join(', ')} · Interests: {record.intake.interests.join(', ') || 'not provided'}
                </p>
                <p>
                  {isListed(record) ? 'Listed publicly' : 'Not listed publicly'} · {record.application.reference}
                </p>
                {referral ? (
                  <>
                    <p>
                      Existing referral: {REFERRAL_LABEL[referral.state].label} ·{' '}
                      {referral.origin === 'interest' ? 'Creative interest' : 'Council invitation'}
                    </p>
                    {['interest', 'under_review'].includes(referral.state) ? (
                      <Button
                        disabled={opportunity.state !== 'published'}
                        onClick={() =>
                          perform(
                            (data, ctx) =>
                              inviteCreative(data, ctx, { recordId: record.id, opportunityId: opportunity.id }),
                            'Council invitation recorded for the existing referral.',
                          )
                        }
                      >
                        Invite after interest
                      </Button>
                    ) : null}
                  </>
                ) : (
                  <Button
                    disabled={opportunity.state !== 'published'}
                    onClick={() =>
                      perform(
                        (data, ctx) =>
                          inviteCreative(data, ctx, { recordId: record.id, opportunityId: opportunity.id }),
                        'Invitation recorded.',
                      )
                    }
                  >
                    Invite creative
                  </Button>
                )}
              </li>
            ))}
          </ul>
        ) : (
          <p>No verified records match these filters.</p>
        )}
      </section>
      {REFERRAL_STATES.map((status) =>
        roster[status].length ? (
          <section className="public-card" key={status}>
            <h2>
              {REFERRAL_LABEL[status].label} · {roster[status].length}
            </h2>
            {roster[status].map((referral) => {
              const record = state.data.records.find((item) => item.id === referral.recordId);
              const form = formFor(referral.id);
              const caseFor = cases.find((item) => item.referralId === referral.id);
              const caseForm = caseFor ? caseFormFor(caseFor.id) : { resolution: '', outcome: '' as const };
              const outcomeState = ['completed', 'did_not_attend', 'awaiting_follow_up'].includes(referral.state);
              const openCaseNow = !!caseFor;
              return (
                <article className="readback-group" key={referral.id}>
                  <h3>
                    {record?.intake.displayName ?? 'Creative record'} ·{' '}
                    {referral.origin === 'interest' ? 'Interest' : 'Council invitation'}
                  </h3>
                  <p>
                    {record?.application.reference} ·{' '}
                    {record && isListed(record) ? 'Listed publicly' : 'Private record; not listed publicly'}
                  </p>
                  <p>{REFERRAL_LABEL[referral.state].label}</p>
                  {referral.reason ? <p>Reason: {referral.reason}</p> : null}
                  {status === 'interest' ? (
                    <div className="action-row">
                      <Button onClick={() => act(referral.id, 'review')}>Start review</Button>
                      <Button variant="secondary" onClick={() => act(referral.id, 'offer')}>
                        Offer place
                      </Button>
                      <label className="field-inline">
                        Reason for not selecting
                        <textarea
                          id={`not-selected-${referral.id}`}
                          value={form.reason}
                          onChange={(event) => updateForm(referral.id, { reason: event.target.value })}
                          aria-describedby={actionErrors[referral.id] ? `not-selected-error-${referral.id}` : undefined}
                        />
                      </label>
                      {actionErrors[referral.id] ? (
                        <p id={`not-selected-error-${referral.id}`} role="alert">
                          {actionErrors[referral.id]}
                        </p>
                      ) : null}
                      <Button variant="secondary" onClick={() => act(referral.id, 'not-selected')}>
                        Not selected
                      </Button>
                    </div>
                  ) : null}
                  {status === 'under_review' ? (
                    <div className="action-row">
                      <Button onClick={() => act(referral.id, 'offer')}>Offer place</Button>
                      <label className="field-inline">
                        Reason for not selecting
                        <textarea
                          id={`not-selected-${referral.id}`}
                          value={form.reason}
                          onChange={(event) => updateForm(referral.id, { reason: event.target.value })}
                          aria-describedby={actionErrors[referral.id] ? `not-selected-error-${referral.id}` : undefined}
                        />
                      </label>
                      {actionErrors[referral.id] ? (
                        <p id={`not-selected-error-${referral.id}`} role="alert">
                          {actionErrors[referral.id]}
                        </p>
                      ) : null}
                      <Button variant="secondary" onClick={() => act(referral.id, 'not-selected')}>
                        Not selected
                      </Button>
                    </div>
                  ) : null}
                  {status === 'offered' ? (
                    <p>Waiting for the creative to respond. This offer does not hold a place.</p>
                  ) : null}
                  {status === 'accepted' ? (
                    <>
                      <label className="field-inline">
                        Practical instructions for confirmation
                        <textarea
                          value={form.instructions}
                          onChange={(event) => updateForm(referral.id, { instructions: event.target.value })}
                        />
                      </label>
                      <Button
                        disabled={cap.remaining <= 0 || opportunity.state !== 'published'}
                        onClick={() => act(referral.id, 'confirm')}
                      >
                        Confirm place
                      </Button>
                      {opportunity.state !== 'published' ? (
                        <p>
                          Confirmation is blocked because this opportunity is {opportunity.state}. The accepted referral
                          remains recorded.
                        </p>
                      ) : cap.remaining <= 0 ? (
                        <p>All places are in use. Confirmation is blocked until a place is available.</p>
                      ) : null}
                    </>
                  ) : null}
                  {status === 'confirmed' ? (
                    <>
                      <p>Instructions: {referral.instructions || 'No instructions recorded yet.'}</p>
                      <label className="field-inline">
                        Practical instructions
                        <textarea
                          id={`instructions-${referral.id}`}
                          value={form.instructions}
                          onChange={(event) => updateForm(referral.id, { instructions: event.target.value })}
                          aria-describedby={actionErrors[referral.id] ? `instructions-error-${referral.id}` : undefined}
                        />
                      </label>
                      {actionErrors[referral.id] ? (
                        <p id={`instructions-error-${referral.id}`} role="alert">
                          {actionErrors[referral.id]}
                        </p>
                      ) : null}
                      <Button variant="secondary" onClick={() => act(referral.id, 'instructions')}>
                        Save instructions
                      </Button>
                      <label className="field-inline">
                        Record outcome
                        <select
                          value={form.outcome}
                          onChange={(event) => updateForm(referral.id, { outcome: event.target.value as OutcomeState })}
                        >
                          <option value="">Choose an outcome</option>
                          <option value="completed">Attended / completed</option>
                          <option value="did_not_attend">Did not attend</option>
                          <option value="awaiting_follow_up">Awaiting follow-up</option>
                        </select>
                      </label>
                      <Button
                        disabled={!form.outcome || !OUTCOME_STATES.includes(form.outcome as OutcomeState)}
                        onClick={() => act(referral.id, 'outcome')}
                      >
                        Record outcome
                      </Button>
                    </>
                  ) : null}
                  {status === 'awaiting_follow_up' ? (
                    <>
                      <p>Outcome: awaiting follow-up. This is a support record, not paid work or income.</p>
                      <label className="field-inline">
                        Record follow-up outcome
                        <select
                          value={form.outcome}
                          onChange={(event) => updateForm(referral.id, { outcome: event.target.value as OutcomeState })}
                        >
                          <option value="">Choose an outcome</option>
                          <option value="completed">Attended / completed</option>
                          <option value="did_not_attend">Did not attend</option>
                          <option value="awaiting_follow_up">Keep awaiting follow-up</option>
                        </select>
                      </label>
                      <Button
                        disabled={!form.outcome || !OUTCOME_STATES.includes(form.outcome as OutcomeState)}
                        onClick={() => act(referral.id, 'outcome')}
                      >
                        Record outcome
                      </Button>
                    </>
                  ) : null}
                  {outcomeState ? (
                    <p>This record tracks support received. It does not mean paid work or income.</p>
                  ) : null}
                  {openCaseNow ? (
                    <CaseResolution
                      key={caseFor!.id}
                      item={caseFor!}
                      form={caseForm}
                      updateForm={(patch) => updateCaseForm(caseFor!.id, patch)}
                    />
                  ) : null}
                  <details>
                    <summary>Referral history</summary>
                    {auditFor(referral.id).length ? (
                      <ol className="timeline-list">
                        {auditFor(referral.id).map((event) => (
                          <li key={event.id}>
                            <strong>{event.action.replaceAll('_', ' ')}</strong>
                            <time>{event.at.slice(0, 10)}</time>
                            {event.reason ? <p>{event.reason}</p> : null}
                            <p>
                              {event.actor.role} · {event.actor.id}
                              {event.via ? ` · relayed by ${event.via}` : ''}
                            </p>
                          </li>
                        ))}
                      </ol>
                    ) : (
                      <p>No recorded actions.</p>
                    )}
                  </details>
                </article>
              );
            })}
          </section>
        ) : null,
      )}
      {feedback ? (
        <p role="status" aria-live="polite">
          {feedback}
        </p>
      ) : null}
    </div>
  );
}

function CaseResolution({
  item,
  form,
  updateForm,
}: {
  item: { id: string; reason: string };
  form: { resolution: string; outcome: OutcomeState | 'keep' | '' };
  updateForm: (patch: Partial<{ resolution: string; outcome: OutcomeState | 'keep' | '' }>) => void;
}) {
  const { run } = useDemo();
  const [message, setMessage] = useState('');
  return (
    <section className="notice notice-warning">
      <h3>Outcome correction request</h3>
      <p>Request: {item.reason}</p>
      <label className="field-inline">
        Council decision
        <select
          value={form.outcome}
          onChange={(event) => updateForm({ outcome: event.target.value as OutcomeState | 'keep' | '' })}
        >
          <option value="">Choose explicitly</option>
          <option value="completed">Correct to attended / completed</option>
          <option value="did_not_attend">Correct to did not attend</option>
          <option value="awaiting_follow_up">Correct to awaiting follow-up</option>
          <option value="keep">Keep the recorded outcome</option>
        </select>
      </label>
      <label className="field-inline">
        Reason for decision
        <textarea value={form.resolution} onChange={(event) => updateForm({ resolution: event.target.value })} />
      </label>
      <Button
        disabled={!form.outcome || !form.resolution.trim()}
        onClick={() => {
          const result = run((data, ctx) =>
            resolveCase(data, ctx, {
              caseId: item.id,
              resolution: form.resolution,
              ...(form.outcome && form.outcome !== 'keep' ? { newOutcome: form.outcome } : {}),
            }),
          );
          setMessage(result.ok ? 'Outcome request resolved.' : result.message);
        }}
      >
        Resolve outcome request
      </Button>
      {message ? <p role="status">{message}</p> : null}
    </section>
  );
}
