import { useEffect, useRef, useState } from 'react';
import { Link, useLocation, useNavigate } from 'react-router';
import { PublicProfileCard } from '../../components/PublicProfileCard';
import { Button, Notice, StatusBadge } from '../../components/ui';
import { INTAKE_FOCUS_TARGETS } from '../../app/focus';
import { enqueueSubmission, intakeValidationErrors, submitIntake } from '../../domain/application';
import { projectPublicIntake } from '../../domain/publicProfile';
import { LISTING_LABEL, TRANSFER_LABEL } from '../../labels';
import { saveDraft } from '../../domain/drafts';
import type { IntakeFields } from '../../domain/types';
import { demoTime, useDemo } from '../../state/store';
import { intakeKey, stepForField } from './intakeHelpers';

export function IntakeReview() {
  const { state, actor, run, setAccess, setIntakeUi } = useDemo();
  const { search } = useLocation();
  const navigate = useNavigate();
  const params = new URLSearchParams(search);
  const recordId = params.get('recordId');
  const requestedDraftId = params.get('draftId');
  const draft = state.data.drafts.find(
    (item) =>
      item.ownerId === actor.id && item.recordId === recordId && (!requestedDraftId || item.id === requestedDraftId),
  );
  const key = intakeKey(actor.id, draft?.id ?? requestedDraftId ?? recordId);
  const meta = state.intakeUi[key];
  const queued =
    meta?.submission?.kind === 'queued' ? state.data.queue.find((item) => item.id === meta.submission?.id) : null;
  const queuedReceipt =
    queued?.status === 'delivered' && queued.deliveredRecordId
      ? (state.data.records.find((item) => item.id === queued.deliveredRecordId) ?? null)
      : null;
  const receipt =
    (meta?.submission?.kind === 'received'
      ? state.data.records.find((item) => item.id === meta.submission?.id)
      : null) ?? queuedReceipt;
  const errors = draft ? intakeValidationErrors(draft.fields) : [];
  const errorRef = useRef<HTMLElement | null>(null);
  const submitting = useRef(false);
  const [feedback, setFeedback] = useState('');
  const [showErrors, setShowErrors] = useState(false);
  const accessOpportunityId =
    state.access.returnOpportunityOwnerId === actor.id ? state.access.returnOpportunityId : null;
  const opportunityId = meta?.returnOpportunityId ?? (!recordId ? accessOpportunityId : null);
  const opportunity = opportunityId ? state.data.opportunities.find((item) => item.id === opportunityId) : null;

  useEffect(() => {
    if (showErrors && errors.length) errorRef.current?.focus();
  }, [errors.length, showErrors]);

  const editLink = (step: 1 | 2 | 3) =>
    `/apply?step=${step}${draft ? `&draftId=${encodeURIComponent(draft.id)}` : ''}${recordId ? `&recordId=${encodeURIComponent(recordId)}` : ''}`;
  const focusOrEditField = (field: string) => {
    const target = document.getElementById(INTAKE_FOCUS_TARGETS[field] ?? '');
    if (target) {
      target.focus();
      target.scrollIntoView({ block: 'nearest' });
      return;
    }
    if (draft)
      navigate(
        `/apply?step=${stepForField(field)}&focus=${encodeURIComponent(field)}&draftId=${encodeURIComponent(draft.id)}${recordId ? `&recordId=${encodeURIComponent(recordId)}` : ''}`,
      );
  };
  const changeFields = (next: IntakeFields) => {
    if (!draft) return;
    const result = run((data, ctx) =>
      saveDraft(data, ctx, { draftId: draft.id, recordId, source: draft.source, fields: next }),
    );
    if (!result.ok) setFeedback(result.message);
  };

  const submit = () => {
    if (!draft) return;
    setShowErrors(true);
    if (errors.length) {
      return;
    }
    if (submitting.current) return;
    submitting.current = true;
    const onDevice = actor.role === 'coordinator' && !state.settings.online;
    const result = onDevice
      ? run((data, ctx) => enqueueSubmission(data, ctx, { draftId: draft.id, optedIn: meta?.optedIn ?? false }))
      : run((data, ctx) => submitIntake(data, ctx, { draftId: draft.id, optedIn: meta?.optedIn ?? false }));
    submitting.current = false;
    if (!result.ok) {
      setFeedback(result.message);
      errorRef.current?.focus();
      return;
    }
    setIntakeUi(key, {
      submission: { kind: onDevice ? 'queued' : 'received', id: result.id! },
      returnOpportunityId: opportunityId ?? null,
    });
    if (opportunityId && state.access.returnOpportunityOwnerId === actor.id)
      setAccess({ returnOpportunityId: null, returnOpportunityOwnerId: null });
  };

  const saveAndExit = () => {
    if (actor.role === 'creative') navigate('/me');
    else setFeedback('Your assisted draft is saved on this device.');
  };

  if (receipt)
    return (
      <section className="public-stack">
        <Notice tone="success">
          <strong>Received by the council</strong>
          <p>
            Reference {receipt.application.reference}. The council will review the information and contact you through
            your chosen follow-up route if needed.
          </p>
        </Notice>
        {meta?.optedIn ? (
          <p>
            <StatusBadge label={LISTING_LABEL.pending_review.label} tone={LISTING_LABEL.pending_review.tone} />
          </p>
        ) : (
          <p>Your listing is private. This choice does not affect support.</p>
        )}
        {opportunity ? (
          <p>
            <Link to={`/opportunities/${opportunity.id}`}>Return to {opportunity.title}</Link>
          </p>
        ) : null}
        <Link to={actor.role === 'coordinator' ? `/coordinator/records/${receipt.id}` : '/me'}>
          {actor.role === 'coordinator' ? 'Open assisted record' : 'Open your application status'}
        </Link>
      </section>
    );
  if (queued)
    return (
      <section className="public-stack">
        <Notice tone={queued.status === 'failed' || queued.status === 'conflict' ? 'danger' : 'warning'}>
          <strong>{TRANSFER_LABEL[queued.status].label}</strong>
          <p>
            Device reference {queued.deviceRef}.{' '}
            {queued.status === 'conflict'
              ? 'Review the changed record before resubmitting.'
              : queued.status === 'failed'
                ? 'Nothing was received. Retry this item from the coordinator workspace when connected.'
                : 'The coordinator can send it when connected.'}
          </p>
        </Notice>
        <Link to="/coordinator">Return to the coordinator workspace</Link>
      </section>
    );
  if (!draft)
    return (
      <section className="public-stack">
        <Notice tone="warning">
          This draft is not available in this account. It may already have been submitted or belongs to another person.
        </Notice>
        <Link to={actor.role === 'creative' ? '/me' : '/apply'}>
          {actor.role === 'creative' ? 'Open your application status' : 'Return to intake'}
        </Link>
      </section>
    );

  const preview = projectPublicIntake('draft-preview', draft.fields, demoTime(state.clock));
  const assisted = draft.source.mode === 'assisted';
  const site = draft.source.siteId ? state.data.sites.find((item) => item.id === draft.source.siteId) : null;
  return (
    <div className="intake-layout">
      {showErrors && errors.length ? (
        <section
          className="notice notice-danger intake-error-summary"
          aria-labelledby="error-summary-title"
          ref={errorRef}
          tabIndex={-1}
        >
          <h2 id="error-summary-title">Check the information before submitting</h2>
          <ul>
            {errors.map((error) => (
              <li key={error.field}>
                <button type="button" className="text-button" onClick={() => focusOrEditField(error.field)}>
                  {error.message}
                </button>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      {feedback ? <Notice tone="warning">{feedback}</Notice> : null}
      <section className="public-card">
        <h2>Check your information</h2>
        <div className="readback-group">
          <h3>
            About you <Link to={editLink(1)}>Edit</Link>
          </h3>
          <dl className="compact-readback">
            <dt>Name for the council record</dt>
            <dd>{draft.fields.name || 'Not added yet'}</dd>
            <dt>Display name</dt>
            <dd>{draft.fields.displayName || 'Not added yet'}</dd>
            <dt>Follow-up</dt>
            <dd>
              {draft.fields.followUp.kind === 'coordinator_mediated'
                ? 'Coordinator-mediated follow-up'
                : draft.fields.followUp.channelLabel || 'Not added yet'}
            </dd>
          </dl>
        </div>
        <div className="readback-group">
          <h3>
            Creative practice <Link to={editLink(2)}>Edit</Link>
          </h3>
          <dl className="compact-readback">
            <dt>Creative domain</dt>
            <dd>{draft.fields.domain || 'Not added yet'}</dd>
            <dt>Creative sub-sector</dt>
            <dd>{draft.fields.subsector || 'Not added yet'}</dd>
            <dt>Specific creative practice</dt>
            <dd>{draft.fields.practice || 'Not added yet'}</dd>
            <dt>Skills</dt>
            <dd>{draft.fields.skills.join(', ') || 'Not added yet'}</dd>
            <dt>General location</dt>
            <dd>{draft.fields.area || 'Not added yet'}</dd>
            <dt>Support interests</dt>
            <dd>{draft.fields.interests.join(', ') || 'None selected'}</dd>
          </dl>
        </div>
        <div className="readback-group">
          <h3>
            Work evidence <Link to={editLink(3)}>Edit</Link>
          </h3>
          {draft.fields.evidence.length ? (
            <ul>
              {draft.fields.evidence.map((item) => (
                <li key={item.id}>
                  {item.kind.replace('_', ' ')}: {item.text || 'Description not added yet'} ·{' '}
                  {item.publicApproved ? 'May be shown if you choose public listing' : 'Kept private'}
                </li>
              ))}
            </ul>
          ) : (
            <p>No work examples added yet.</p>
          )}
        </div>
        <p>
          <strong>Intake source:</strong> {assisted ? 'Coordinator-assisted' : 'Self-service'}
          {assisted && site ? ` · ${site.name}` : ''}
          {assisted ? ` · ${draft.source.coordinatorId} · ${draft.source.capturedOn}` : ''}
        </p>
      </section>
      <Notice tone="info" title="Information use — demo wording, pending council approval">
        <p>
          The council collects the details above to review membership and consider you for support. Authorized council
          staff can see your application. You can correct or ask to withdraw information through the council; a
          coordinator can help you reach them.
        </p>
      </Notice>
      <section className="public-card">
        <h2>Public directory choice</h2>
        <p>This choice is separate from your application. Saying no to a public listing does not affect support.</p>
        <label className="choice-row">
          <input
            type="checkbox"
            checked={meta?.optedIn ?? false}
            onChange={(e) => setIntakeUi(key, { optedIn: e.target.checked })}
          />{' '}
          I want to be considered for the public directory
        </label>
        <h3>Public profile preview</h3>
        <p>
          Only the display name, creative domain, sub-sector, specific practice, skills, general location, and work
          examples you marked OK to show can appear here. This draft is not public.
        </p>
        <PublicProfileCard profile={preview} eyebrow="Draft preview · not publicly listed" draftPreview />
      </section>
      <section className="public-card">
        <label className="choice-row">
          <input
            id="intake-acknowledged"
            type="checkbox"
            checked={draft.fields.acknowledged}
            onChange={(e) => changeFields({ ...draft.fields, acknowledged: e.target.checked })}
          />{' '}
          I understand what information is collected and how it is used.
        </label>
        <p>Required to submit. This acknowledges the notice; it does not opt you into the public directory.</p>
      </section>
      <div className="action-row">
        <Link className="btn btn-secondary" to={editLink(3)}>
          Edit intake
        </Link>
        <Button variant="secondary" onClick={saveAndExit}>
          Save draft
        </Button>
        <Button onClick={submit}>Submit application</Button>
      </div>
    </div>
  );
}
