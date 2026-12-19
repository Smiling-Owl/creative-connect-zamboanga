import { useRef, useState, type FormEvent } from 'react';
import { Link, useParams } from 'react-router';
import { AccessDenied, Button, Notice, Simulated, StatusBadge } from '../../components/ui';
import { inviteAccount } from '../../domain/account';
import { assistProfileUpdate, recordFollowupNote } from '../../domain/coordinator';
import { openCase } from '../../domain/cases';
import { intakeValidationErrors } from '../../domain/application';
import { coordinatorWorkspace } from '../../domain/selectors';
import { respondToOffer } from '../../domain/referral';
import type { IntakeFields } from '../../domain/types';
import { focusProfileField, ProfileFieldsEditor } from '../../components/ProfileFieldsEditor';
import { APPLICATION_LABEL, REFERRAL_LABEL } from '../../labels';
import { useDemo } from '../../state/store';

export function AssistedRecord() {
  const { recordId = '' } = useParams();
  const { state, actor, run } = useDemo();
  const [note, setNote] = useState('');
  const [feedback, setFeedback] = useState('');
  const [relayForms, setRelayForms] = useState<
    Record<string, { agreed: boolean; response: 'accept' | 'decline'; reason: string }>
  >({});
  const [outcomeForms, setOutcomeForms] = useState<Record<string, { agreed: boolean; reason: string }>>({});
  const [assistedFields, setAssistedFields] = useState<IntakeFields | null>(null);
  const [updateAgreed, setUpdateAgreed] = useState(false);
  const [updateErrors, setUpdateErrors] = useState<{ field: string; message: string }[]>([]);
  const [caseKind, setCaseKind] = useState<'profile_correction' | 'withdrawal'>('profile_correction');
  const [caseReason, setCaseReason] = useState('');
  const [caseAgreed, setCaseAgreed] = useState(false);
  const updateConsentRef = useRef<HTMLInputElement | null>(null);
  const caseConsentRef = useRef<HTMLInputElement | null>(null);
  const workspace = coordinatorWorkspace(state.data, actor);
  const record = workspace.records.find((item) => item.id === recordId);
  if (!record) return <AccessDenied title="Assisted record" />;

  const profileFields = assistedFields ?? record.intake;
  const recordCases = state.data.cases.filter((item) => item.recordId === record.id);
  const linkedAlias = record.application.duplicate?.status === 'linked';
  const referrals = state.data.referrals.filter((item) => item.recordId === record.id);
  const events = state.data.audit
    .filter(
      (item) =>
        item.entityId === record.id ||
        referrals.some((referral) => item.entityId === referral.id) ||
        recordCases.some((caseItem) => item.entityId === caseItem.id),
    )
    .slice(-12)
    .reverse();
  const resultMessage = (result: ReturnType<typeof run>, success: string) => {
    setFeedback(result.ok ? success : result.message);
  };
  const updateRelayForm = (
    referralId: string,
    update: Partial<{ agreed: boolean; response: 'accept' | 'decline'; reason: string }>,
  ) => {
    setRelayForms((current) => {
      const previous = current[referralId] ?? { agreed: false, response: 'accept' as const, reason: '' };
      const payloadChanged =
        ('response' in update && update.response !== previous.response) ||
        ('reason' in update && update.reason !== previous.reason);
      return { ...current, [referralId]: { ...previous, ...update, ...(payloadChanged ? { agreed: false } : {}) } };
    });
  };
  const updateOutcomeForm = (referralId: string, update: Partial<{ agreed: boolean; reason: string }>) => {
    setOutcomeForms((current) => {
      const previous = current[referralId] ?? { agreed: false, reason: '' };
      const payloadChanged = 'reason' in update && update.reason !== previous.reason;
      return { ...current, [referralId]: { ...previous, ...update, ...(payloadChanged ? { agreed: false } : {}) } };
    });
  };
  const handleNote = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const result = run((data, ctx) => recordFollowupNote(data, ctx, { recordId: record.id, note }));
    if (result.ok) setNote('');
    resultMessage(result, 'Follow-up note added to the record timeline.');
  };
  const submitProfileUpdate = () => {
    const errors = intakeValidationErrors(profileFields);
    if (errors.length) {
      setUpdateErrors(errors);
      focusProfileField(errors[0]!.field);
      return;
    }
    setUpdateErrors([]);
    if (!updateAgreed) {
      setFeedback('Confirm that the person agreed to these exact profile changes before sending.');
      updateConsentRef.current?.focus();
      return;
    }
    const fields = {
      ...profileFields,
      skills: profileFields.skills.map((item) => item.trim()).filter(Boolean),
      interests: profileFields.interests.map((item) => item.trim()).filter(Boolean),
    };
    const result = run((data, ctx) =>
      assistProfileUpdate(data, ctx, { recordId: record.id, fields, personAgreed: updateAgreed }),
    );
    resultMessage(
      result,
      'The agreed profile update was recorded. Membership stays verified; reviewed public changes wait for the council.',
    );
    setUpdateAgreed(false);
    if (result.ok) {
      const savedRecord = result.data.records.find((item) => item.id === record.id);
      if (savedRecord) setAssistedFields(structuredClone(savedRecord.intake));
    }
  };
  const submitProfileCase = () => {
    if (!caseReason.trim()) {
      setFeedback('Add a reason for the request.');
      document.getElementById('assisted-case-reason')?.focus();
      return;
    }
    if (!caseAgreed) {
      setFeedback('Confirm that the person agreed to this exact request before sending.');
      caseConsentRef.current?.focus();
      return;
    }
    const result = run((data, ctx) =>
      openCase(data, ctx, { kind: caseKind, recordId: record.id, reason: caseReason, personAgreed: caseAgreed }),
    );
    resultMessage(
      result,
      caseKind === 'withdrawal'
        ? 'Withdrawal request sent. This profile is now removed from the public directory.'
        : 'Profile correction request sent to the council.',
    );
    setCaseAgreed(false);
    if (result.ok) setCaseReason('');
  };

  return (
    <div className="coordinator-stack">
      <p>
        <Link to="/coordinator">← Back to coordinator workspace</Link>
      </p>
      <section className="public-card">
        <div className="record-heading">
          <div>
            <p className="eyebrow">{record.application.reference}</p>
            <h2>{record.intake.displayName}</h2>
          </div>
          <StatusBadge
            label={APPLICATION_LABEL[record.application.state].label}
            tone={APPLICATION_LABEL[record.application.state].tone}
          />
        </div>
        <p>General location: {record.intake.area}</p>
        <p>
          Creative domain: {record.intake.domain} · Sub-sector: {record.intake.subsector} · Specific practice:{' '}
          {record.intake.practice}
        </p>
        <p>Skills: {record.intake.skills.join(', ')}</p>
        <p>
          Source: Assisted registration at{' '}
          {state.data.sites.find((site) => site.id === record.siteId)?.name ?? 'assigned site'} on{' '}
          {record.source.capturedOn}.
        </p>
        <p>
          Permission readback: Information-use notice acknowledged. Public listing choice:{' '}
          {record.optedIn ? 'opted in' : 'not opted in'}. Work examples:{' '}
          {record.intake.evidence.filter((entry) => entry.publicApproved).length} approved to show publicly.
        </p>
        <p>
          Follow-up:{' '}
          {record.intake.followUp.kind === 'coordinator_mediated'
            ? 'Coordinator-mediated'
            : `Person’s own channel (${record.intake.followUp.channelLabel})`}
          . Private contact details are not shown here.
        </p>
        {record.application.state === 'changes_requested' && record.application.reason ? (
          <Notice tone="warning" title="Current council request">
            {record.application.reason}
            <p>
              <Link to={`/apply?recordId=${encodeURIComponent(record.id)}`}>Help correct this same record</Link>
            </p>
          </Notice>
        ) : null}
        <div className="action-row">
          {record.application.state === 'changes_requested' ? (
            <Link className="btn btn-secondary" to={`/apply?recordId=${encodeURIComponent(record.id)}`}>
              Help correct
            </Link>
          ) : null}
          <Button
            variant="secondary"
            disabled={!state.settings.online}
            onClick={() => {
              const result = run((data, ctx) => inviteAccount(data, ctx, { recordId: record.id }));
              const code = result.ok ? result.data.records.find((entry) => entry.id === record.id)?.inviteCode : null;
              resultMessage(
                result,
                `Simulated invitation ready${code ? `: ${code}` : ''}. The person can claim this same record in Account access.`,
              );
            }}
          >
            {record.inviteCode ? 'Show account invitation' : 'Send account invitation'}
          </Button>
        </div>
        {!state.settings.online ? (
          <p className="muted">Requires a connection. This invitation cannot be prepared while offline.</p>
        ) : null}
      </section>

      {feedback ? (
        <p role="status" aria-live="polite">
          {feedback}
        </p>
      ) : null}
      {record.application.state === 'changes_requested' ? (
        <section className="public-card">
          <h2>Help correct this record</h2>
          <p>Continue the correction for the same record and council reference.</p>
          <Link className="btn btn-primary" to={`/apply?recordId=${encodeURIComponent(record.id)}`}>
            Open correction intake
          </Link>
        </section>
      ) : null}

      {record.application.state === 'verified' && !linkedAlias ? (
        <>
          <section className="public-card">
            <h2>Help maintain this verified profile</h2>
            <p>
              This is an assisted update to the same council record. No personal account is required. The person must
              agree to the exact details before you send them. Public content changes may wait for council review;
              membership stays verified.
            </p>
            <ProfileFieldsEditor
              fields={profileFields}
              onChange={(fields) => {
                setAssistedFields(fields);
                setUpdateAgreed(false);
                setUpdateErrors([]);
              }}
              coordinatorId={actor.id}
              errors={updateErrors}
            />
            <label className="check-field">
              <input
                ref={updateConsentRef}
                type="checkbox"
                checked={updateAgreed}
                onChange={(event) => setUpdateAgreed(event.target.checked)}
              />{' '}
              The person reviewed and agreed to this exact profile update.
            </label>
            <Button disabled={!state.settings.online} onClick={submitProfileUpdate}>
              Send agreed profile update
            </Button>
            {!state.settings.online ? (
              <p className="muted">A connection is required. This verified-profile update is not queued offline.</p>
            ) : null}
          </section>
          <section className="public-card">
            <h2>Request help from the council</h2>
            <p>
              Ask permission before sending either request. A withdrawal request removes a public listing immediately.
              The council handles both requests online.
            </p>
            <label className="field-inline">
              Request type
              <select
                value={caseKind}
                onChange={(event) => {
                  setCaseKind(event.target.value as typeof caseKind);
                  setCaseAgreed(false);
                }}
              >
                <option value="profile_correction">Profile correction</option>
                <option value="withdrawal">Withdrawal</option>
              </select>
            </label>
            <label className="field-inline">
              Reason
              <textarea
                id="assisted-case-reason"
                rows={3}
                value={caseReason}
                onChange={(event) => {
                  setCaseReason(event.target.value);
                  setCaseAgreed(false);
                }}
              />
            </label>
            <label className="check-field">
              <input
                ref={caseConsentRef}
                type="checkbox"
                checked={caseAgreed}
                onChange={(event) => setCaseAgreed(event.target.checked)}
              />{' '}
              The person agreed to send this exact request to the council.
            </label>
            <Button
              disabled={
                !state.settings.online || recordCases.some((item) => item.kind === caseKind && item.state === 'open')
              }
              variant={caseKind === 'withdrawal' ? 'danger' : 'secondary'}
              onClick={submitProfileCase}
            >
              {caseKind === 'withdrawal' ? 'Send withdrawal request' : 'Send correction request'}
            </Button>
            {!state.settings.online ? (
              <p className="muted">A connection is required. Requests are not queued offline.</p>
            ) : null}
          </section>
        </>
      ) : null}
      {recordCases.length ? (
        <section className="public-card">
          <h2>Requests on this record</h2>
          <ol className="timeline-list">
            {recordCases
              .slice()
              .reverse()
              .map((item) => (
                <li key={item.id}>
                  <strong>
                    {item.kind.replaceAll('_', ' ')} · {item.state === 'open' ? 'Waiting for council' : 'Resolved'}
                  </strong>
                  <p>{item.reason}</p>
                  {item.resolution ? (
                    <p>
                      <strong>Council note:</strong> {item.resolution}
                    </p>
                  ) : null}
                </li>
              ))}
          </ol>
        </section>
      ) : null}

      <section className="public-card">
        <h2>Follow-up</h2>
        <form onSubmit={handleNote}>
          <label className="field-inline" htmlFor="followup-note">
            Record a follow-up note
            <textarea
              id="followup-note"
              value={note}
              onChange={(event) => setNote(event.target.value)}
              required
              maxLength={500}
            />
          </label>
          <p className="muted">Keep this to a brief, relevant note. Do not add personal contact details.</p>
          <Button type="submit">Save follow-up note</Button>
        </form>
      </section>

      <section className="public-card">
        <h2>Referral timeline</h2>
        {referrals.length ? (
          <div className="referral-list">
            {referrals.map((referral) => {
              const opportunity = state.data.opportunities.find((item) => item.id === referral.opportunityId);
              const relay = relayForms[referral.id] ?? { agreed: false, response: 'accept' as const, reason: '' };
              const outcomeForm = outcomeForms[referral.id] ?? { agreed: false, reason: '' };
              const outcomeCases = recordCases.filter(
                (item) => item.kind === 'outcome_correction' && item.referralId === referral.id,
              );
              const hasOutcome = ['completed', 'did_not_attend', 'awaiting_follow_up'].includes(referral.state);
              return (
                <article key={referral.id}>
                  <h3>{opportunity?.title ?? 'Opportunity'}</h3>
                  <StatusBadge
                    label={REFERRAL_LABEL[referral.state].label}
                    tone={REFERRAL_LABEL[referral.state].tone}
                  />
                  <p>
                    {referral.origin === 'invitation' ? 'Council invitation' : 'Creative interest'} · updated{' '}
                    {referral.updatedAt.slice(0, 10)}
                  </p>
                  {referral.instructions ? <p>Instructions: {referral.instructions}</p> : null}
                  {referral.reason ? <p>Reason: {referral.reason}</p> : null}
                  {referral.state === 'offered' ? (
                    <form
                      className="relay-form"
                      onSubmit={(event) => {
                        event.preventDefault();
                        if (!relay.agreed) {
                          setFeedback('Confirm the person agreed before relaying their response.');
                          return;
                        }
                        const result = run((data, ctx) =>
                          respondToOffer(data, ctx, {
                            referralId: referral.id,
                            response: relay.response,
                            reason: relay.response === 'decline' ? relay.reason : undefined,
                          }),
                        );
                        resultMessage(
                          result,
                          `The person’s ${relay.response === 'accept' ? 'acceptance' : 'decline'} was relayed and recorded with coordinator assistance.`,
                        );
                        updateRelayForm(referral.id, { agreed: false });
                      }}
                    >
                      <label className="field-inline">
                        Response
                        <select
                          value={relay.response}
                          onChange={(event) =>
                            updateRelayForm(referral.id, { response: event.target.value as 'accept' | 'decline' })
                          }
                        >
                          <option value="accept">Accept offer</option>
                          <option value="decline">Decline offer</option>
                        </select>
                      </label>
                      {relay.response === 'decline' ? (
                        <label className="field-inline">
                          Reason for declining
                          <textarea
                            value={relay.reason}
                            onChange={(event) => updateRelayForm(referral.id, { reason: event.target.value })}
                            required
                          />
                        </label>
                      ) : null}
                      <label className="check-field">
                        <input
                          type="checkbox"
                          checked={relay.agreed}
                          onChange={(event) => updateRelayForm(referral.id, { agreed: event.target.checked })}
                        />{' '}
                        The person told me they agree with this response.
                      </label>
                      <Button type="submit">Relay response</Button>
                    </form>
                  ) : null}
                  {hasOutcome ? (
                    <section className="notice notice-info">
                      <h4>Outcome correction request</h4>
                      {outcomeCases.length
                        ? outcomeCases.map((caseItem) => (
                            <p key={caseItem.id}>
                              {caseItem.state === 'open'
                                ? 'Waiting for council'
                                : `Resolved: ${caseItem.resolution ?? ''}`}{' '}
                              · {caseItem.reason}
                            </p>
                          ))
                        : null}
                      {!outcomeCases.some((item) => item.state === 'open') ? (
                        <>
                          <label className="field-inline">
                            Reason the person gives
                            <textarea
                              value={outcomeForm.reason}
                              onChange={(event) => updateOutcomeForm(referral.id, { reason: event.target.value })}
                            />
                          </label>
                          <label className="check-field">
                            <input
                              type="checkbox"
                              checked={outcomeForm.agreed}
                              onChange={(event) => updateOutcomeForm(referral.id, { agreed: event.target.checked })}
                            />{' '}
                            The person agreed to this exact outcome-correction request.
                          </label>
                          <Button
                            disabled={!state.settings.online || !outcomeForm.reason.trim()}
                            onClick={() => {
                              if (!outcomeForm.agreed) {
                                setFeedback('Confirm the person agreed to this exact request.');
                                return;
                              }
                              const result = run((data, ctx) =>
                                openCase(data, ctx, {
                                  kind: 'outcome_correction',
                                  recordId: record.id,
                                  referralId: referral.id,
                                  reason: outcomeForm.reason,
                                  personAgreed: true,
                                }),
                              );
                              resultMessage(result, 'Outcome-correction request sent to the council.');
                              if (result.ok) updateOutcomeForm(referral.id, { agreed: false, reason: '' });
                            }}
                          >
                            Request outcome correction
                          </Button>
                          {!state.settings.online ? (
                            <p>A connection is required. This request is not queued offline.</p>
                          ) : null}
                        </>
                      ) : null}
                    </section>
                  ) : null}
                </article>
              );
            })}
          </div>
        ) : (
          <p>No referrals for this record.</p>
        )}
      </section>

      <section className="public-card">
        <h2>Application and referral timeline</h2>
        {events.length ? (
          <ol className="timeline-list">
            {events.map((event) => (
              <li key={event.id}>
                <strong>
                  {event.action === 'followup_note_recorded'
                    ? 'Follow-up note recorded'
                    : event.action === 'received'
                      ? 'Received by the council'
                      : event.action === 'changes_requested'
                        ? 'Changes requested'
                        : event.action === 'offer_response_relayed'
                          ? 'Offer response relayed'
                          : event.action.replaceAll('_', ' ')}
                </strong>
                <time>{event.at.slice(0, 10)}</time>
                {event.reason ? <p>{event.reason}</p> : null}
                {event.via ? <p>With coordinator assistance ({event.via}).</p> : null}
              </li>
            ))}
          </ol>
        ) : (
          <p>No timeline events are available.</p>
        )}
      </section>
      <Simulated>
        coordinator actions are recorded as assistance in the simulated record timeline. No approval, decline, or
        role-grant actions are available here.
      </Simulated>
    </div>
  );
}
