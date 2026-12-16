import { useState } from 'react';
import { Link, useNavigate } from 'react-router';
import { OpportunityDetail } from '../public/OpportunityDetail';
import { Button, ConfirmDialog, Notice, StatusBadge } from '../../components/ui';
import {
  cancelOpportunity,
  closeOpportunity,
  createOpportunity,
  publishOpportunity,
  updateOpportunity,
  validateOpportunity,
  type OpportunityInput,
} from '../../domain/opportunity';
import { opportunityCapacity } from '../../domain/selectors';
import { OPPORTUNITY_LABEL, REFERRAL_LABEL } from '../../labels';
import type { Opportunity } from '../../domain/types';
import { demoTime, useDemo } from '../../state/store';
import { opportunityFieldTarget } from './opportunityEditorHelpers';

const EMPTY_FIELDS = (ownerId: string): OpportunityInput => ({
  title: '',
  type: 'workshop',
  provider: '',
  description: '',
  eligibility: '',
  costLabel: '',
  capacity: 1,
  dateLabel: '',
  deadline: '',
  locationMode: '',
  ownerId,
  nextStep: '',
  contactRoute: 'Council contact route (placeholder — not yet approved).',
});

function toInput(opportunity: Opportunity): OpportunityInput {
  return {
    title: opportunity.title,
    type: opportunity.type,
    provider: opportunity.provider,
    description: opportunity.description,
    eligibility: opportunity.eligibility,
    costLabel: opportunity.costLabel,
    capacity: opportunity.capacity,
    dateLabel: opportunity.dateLabel,
    deadline: opportunity.deadline,
    locationMode: opportunity.locationMode,
    ownerId: opportunity.ownerId,
    nextStep: opportunity.nextStep,
    contactRoute: opportunity.contactRoute,
  };
}

export function OpportunityEditor({ opportunityId }: { opportunityId: string }) {
  const { state, actor, run } = useDemo();
  const navigate = useNavigate();
  const opportunity = state.data.opportunities.find((item) => item.id === opportunityId);
  const isNew = opportunityId === 'new';
  const [fields, setFields] = useState<OpportunityInput>(() =>
    opportunity ? toInput(opportunity) : EMPTY_FIELDS('Council team (fictional)'),
  );
  const [error, setError] = useState('');
  const [feedback, setFeedback] = useState('');
  const [fieldErrors, setFieldErrors] = useState<string[]>([]);
  const [confirmMaterial, setConfirmMaterial] = useState(false);
  const [cancelReason, setCancelReason] = useState('');
  const [dialog, setDialog] = useState<'close' | 'cancel' | 'cancel-confirm' | null>(null);
  const isReadOnly = !!opportunity && (opportunity.state === 'closed' || opportunity.state === 'cancelled');
  const cap = opportunity ? opportunityCapacity(state.data, opportunity.id) : null;
  const confirmed = opportunity
    ? state.data.referrals.filter((item) => item.opportunityId === opportunity.id && item.state === 'confirmed')
    : [];
  const accepted = opportunity
    ? state.data.referrals.filter((item) => item.opportunityId === opportunity.id && item.state === 'accepted')
    : [];
  const active = opportunity
    ? state.data.referrals.filter(
        (item) =>
          item.opportunityId === opportunity.id &&
          ['interest', 'under_review', 'offered', 'accepted', 'confirmed'].includes(item.state),
      )
    : [];
  const affectedNames = confirmed.map(
    (item) => state.data.records.find((record) => record.id === item.recordId)?.intake.displayName ?? 'Creative',
  );
  const acceptedNames = accepted.map(
    (item) => state.data.records.find((record) => record.id === item.recordId)?.intake.displayName ?? 'Creative',
  );
  if (!isNew && !opportunity)
    return (
      <section className="public-card">
        <h2>Opportunity not found</h2>
        <Link to="/council/opportunities">Return to opportunity management</Link>
      </section>
    );
  const setField = <K extends keyof OpportunityInput>(key: K, value: OpportunityInput[K]) => {
    setFields((current) => ({ ...current, [key]: value }));
    setError('');
    setFieldErrors([]);
    setConfirmMaterial(false);
  };
  const focusInvalid = (message: string) => {
    const target = opportunityFieldTarget(message);
    setError(message);
    setFieldErrors([target]);
    document.getElementById(target)?.focus();
  };
  const validate = () => {
    const problem = validateOpportunity(fields);
    if (problem) {
      focusInvalid(problem);
      return false;
    }
    return true;
  };
  const save = (acceptMaterialChange = false) => {
    if (!validate()) return;
    const materialsChanged =
      !!opportunity &&
      opportunity.state === 'published' &&
      ['dateLabel', 'locationMode', 'costLabel'].some(
        (key) => opportunity[key as keyof Opportunity] !== fields[key as keyof OpportunityInput],
      );
    if (materialsChanged && confirmed.length && !acceptMaterialChange) {
      setConfirmMaterial(true);
      return;
    }
    const result = run((data, ctx) =>
      opportunity ? updateOpportunity(data, ctx, { id: opportunity.id, fields }) : createOpportunity(data, ctx, fields),
    );
    setFeedback(result.ok ? 'Opportunity details saved.' : result.message);
    if (result.ok) {
      setError('');
      setFieldErrors([]);
      setConfirmMaterial(false);
      if (!opportunity && result.id) navigate(`/council/opportunities/${result.id}/edit`, { replace: true });
    } else {
      setError(result.message);
      if (result.code === 'capacity_below_used') {
        setFieldErrors(['opp-capacity']);
        document.getElementById('opp-capacity')?.focus();
      }
    }
  };
  const publish = () => {
    if (!opportunity) {
      setFeedback('Save this opportunity before publishing it.');
      return;
    }
    if (JSON.stringify(fields) !== JSON.stringify(toInput(opportunity))) {
      setFeedback('Save the current opportunity details before publishing.');
      return;
    }
    const result = run((data, ctx) => publishOpportunity(data, ctx, { id: opportunity.id }));
    setFeedback(result.ok ? 'Opportunity published.' : result.message);
  };
  const close = () => {
    if (!opportunity) return;
    const result = run((data, ctx) => closeOpportunity(data, ctx, { id: opportunity.id }));
    setFeedback(
      result.ok
        ? 'Opportunity closed. Accepted creatives remain accepted and cannot be confirmed after closing.'
        : result.message,
    );
    setDialog(null);
  };
  const cancel = () => {
    if (!opportunity) return;
    const result = run((data, ctx) => cancelOpportunity(data, ctx, { id: opportunity.id, reason: cancelReason }));
    setFeedback(
      result.ok
        ? 'Opportunity cancelled. Active referrals were cancelled; recorded outcomes remain unchanged.'
        : result.message,
    );
    if (result.ok) setCancelReason('');
    setDialog(null);
  };
  const input = (
    key: keyof OpportunityInput,
    label: string,
    id: string,
    kind: 'text' | 'textarea' | 'number' | 'date' = 'text',
  ) => (
    <label className="field-inline" key={key}>
      {label}
      {kind === 'textarea' ? (
        <textarea
          id={id}
          value={String(fields[key])}
          aria-invalid={fieldErrors.includes(id) || undefined}
          aria-describedby={fieldErrors.includes(id) ? `${id}-error` : undefined}
          onChange={(event) => setField(key, event.target.value as OpportunityInput[typeof key])}
        />
      ) : (
        <input
          id={id}
          type={kind}
          min={kind === 'number' ? 1 : undefined}
          value={String(fields[key])}
          aria-invalid={fieldErrors.includes(id) || undefined}
          aria-describedby={fieldErrors.includes(id) ? `${id}-error` : undefined}
          onChange={(event) =>
            setField(
              key,
              (kind === 'number' ? Number(event.target.value) : event.target.value) as OpportunityInput[typeof key],
            )
          }
        />
      )}
      {fieldErrors.includes(id) && error ? (
        <span id={`${id}-error`} className="field-hint">
          {error}
        </span>
      ) : null}
    </label>
  );
  const previewOpportunity = opportunity
    ? { ...opportunity, ...fields }
    : { ...EMPTY_FIELDS(actor.id), ...fields, id: 'preview', state: 'draft' as const, cancelReason: null };
  return (
    <div className="public-stack">
      <p>
        <Link to="/council/opportunities">← Opportunity management</Link>
      </p>
      <section className="public-card">
        <h2>{isNew ? 'New opportunity' : opportunity?.title}</h2>
        {isReadOnly ? (
          <Notice tone="warning">
            This opportunity is {opportunity?.state} and read-only. Its details remain visible to people with a
            referral.
          </Notice>
        ) : null}
        {!isReadOnly ? (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              save();
            }}
            noValidate
          >
            {error ? (
              <p role="alert" className="notice notice-warning">
                {error}
              </p>
            ) : null}
            {input('title', 'Title', 'opp-title')}
            <label className="field-inline">
              Type
              <select
                value={fields.type}
                onChange={(event) => setField('type', event.target.value as OpportunityInput['type'])}
              >
                <option value="workshop">Workshop</option>
                <option value="clinic">Clinic</option>
                <option value="support">Support</option>
                <option value="other">Other, including descriptive grant or contract information</option>
              </select>
            </label>
            {input('provider', 'Fictional provider', 'opp-provider')}
            {input('description', 'Description', 'opp-description', 'textarea')}
            {input('eligibility', 'Eligibility', 'opp-eligibility', 'textarea')}
            {input('costLabel', 'Cost or fee information', 'opp-cost')}
            {input('capacity', 'Capacity', 'opp-capacity', 'number')}
            {input('dateLabel', 'Date or schedule', 'opp-date')}
            {input('deadline', 'Deadline', 'opp-deadline', 'date')}
            {input('locationMode', 'Location or delivery mode', 'opp-location')}
            {input('ownerId', 'Responsible council owner', 'opp-owner')}
            {input('nextStep', 'Next step and confirmation process', 'opp-next-step', 'textarea')}
            {input('contactRoute', 'Council contact route', 'opp-contact', 'textarea')}
            <div className="action-row">
              <Button type="submit">Save draft details</Button>
              {opportunity?.state === 'draft' ? <Button onClick={publish}>Publish opportunity</Button> : null}
            </div>
          </form>
        ) : null}
        {opportunity?.state === 'published' ? (
          <>
            <div className="action-row">
              <Button variant="secondary" onClick={() => setDialog('close')}>
                Close opportunity
              </Button>
              <Button variant="danger" onClick={() => setDialog('cancel')}>
                Cancel opportunity
              </Button>
            </div>
            {active.length ? <p>{active.length} active referrals are affected by cancellation.</p> : null}
            {accepted.length ? (
              <Notice tone="warning">
                These creatives accepted but do not yet have confirmed places: {acceptedNames.join(', ')}. Closing
                leaves their referrals accepted and blocks confirmation. Review them before closing; cancel this
                opportunity if it must end immediately.
              </Notice>
            ) : null}
          </>
        ) : null}
      </section>
      {confirmMaterial ? (
        <Notice tone="warning" title="Confirmed places need review again">
          <p>
            Changing the date, location or cost returns confirmed places to accepted. The listed creatives must be
            confirmed again:
          </p>
          <ul>
            {affectedNames.map((name, index) => (
              <li key={`${name}-${index}`}>{name}</li>
            ))}
          </ul>
          <Button onClick={() => save(true)}>Review and save material changes</Button>
          <Button variant="secondary" onClick={() => setConfirmMaterial(false)}>
            Keep editing
          </Button>
        </Notice>
      ) : null}
      {feedback ? (
        <p role="status" aria-live="polite">
          {feedback}
        </p>
      ) : null}
      {isNew || (opportunity && cap) ? (
        <section className="public-card">
          <h2>Public preview</h2>
          <p>
            Preview uses the same opportunity details shown on the public page. This draft is not public until
            published.
          </p>
          <StatusBadge
            label={OPPORTUNITY_LABEL[opportunity?.state ?? 'draft'].label}
            tone={OPPORTUNITY_LABEL[opportunity?.state ?? 'draft'].tone}
          />
          <OpportunityDetail
            opportunity={previewOpportunity}
            remaining={Math.max(0, fields.capacity - (cap?.used ?? 0))}
            at={demoTime(state.clock)}
            draftPreview={previewOpportunity.state === 'draft'}
          />
        </section>
      ) : null}
      <ConfirmDialog
        open={dialog === 'close'}
        title="Close this opportunity?"
        message={`${accepted.length} accepted creatives will remain without a confirmed place: ${acceptedNames.join(', ') || 'none'}. Confirmation is blocked after closing.`}
        confirmLabel="Close opportunity"
        onCancel={() => setDialog(null)}
        onConfirm={close}
      />
      <ConfirmDialog
        open={dialog === 'cancel-confirm'}
        title="Confirm opportunity cancellation"
        message={`Reason: ${cancelReason.trim()}. Active referrals affected (${active.length}): ${active.map((item) => state.data.records.find((record) => record.id === item.recordId)?.intake.displayName ?? 'Creative').join(', ') || 'none'}. Recorded outcomes remain unchanged.`}
        confirmLabel="Confirm cancellation"
        onCancel={() => setDialog('cancel')}
        onConfirm={cancel}
      />
      {dialog === 'cancel' ? (
        <section className="public-card">
          <h2>Cancel opportunity</h2>
          <p>
            Cancellation changes active referrals to cancelled and keeps completed, did-not-attend, and
            awaiting-follow-up outcomes unchanged.
          </p>
          <p>Active referrals affected: {active.length}</p>
          <ul>
            {active.map((item) => (
              <li key={item.id}>
                {state.data.records.find((record) => record.id === item.recordId)?.intake.displayName ?? 'Creative'} ·{' '}
                {REFERRAL_LABEL[item.state].label}
              </li>
            ))}
          </ul>
          <label className="field-inline">
            Reason for cancellation
            <textarea value={cancelReason} onChange={(event) => setCancelReason(event.target.value)} required />
          </label>
          <div className="action-row">
            <Button variant="danger" disabled={!cancelReason.trim()} onClick={() => setDialog('cancel-confirm')}>
              Review cancellation
            </Button>
            <Button variant="secondary" onClick={() => setDialog(null)}>
              Keep opportunity
            </Button>
          </div>
        </section>
      ) : null}
    </div>
  );
}
