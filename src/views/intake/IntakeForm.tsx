import { useEffect, useRef, useState } from 'react';
import { Link, useLocation, useNavigate } from 'react-router';
import { Button, Notice, StatusBadge } from '../../components/ui';
import { INTAKE_FOCUS_TARGETS } from '../../app/focus';
import { intakeValidationErrors } from '../../domain/application';
import { saveDraft } from '../../domain/drafts';
import { CREATIVE_DOMAINS, creativeSubsectorsFor } from '../../domain/taxonomy';
import type { IntakeFields } from '../../domain/types';
import { useDemo } from '../../state/store';
import { AREAS, INTERESTS, blankFields, domainExample, intakeKey, sourceForToday, stepForField } from './intakeHelpers';

export function IntakeForm() {
  const { state, actor, run, setIntakeUi } = useDemo();
  const { search } = useLocation();
  const navigate = useNavigate();
  const params = new URLSearchParams(search);
  const requestedRecordId = params.get('recordId');
  const requestedDraftId = params.get('draftId');
  const requestedFocus = params.get('focus');
  const stepParam = Number(params.get('step'));
  const correctionRecord = requestedRecordId
    ? state.data.records.find(
        (record) =>
          record.id === requestedRecordId &&
          record.application.state === 'changes_requested' &&
          (actor.role === 'creative'
            ? record.personId === actor.id
            : actor.role === 'coordinator' &&
              record.siteId === actor.siteId &&
              record.application.state === 'changes_requested'),
      )
    : null;
  const hasRecord = state.data.records.some((record) => record.personId === actor.id);
  const draft = state.data.drafts.find(
    (item) =>
      item.ownerId === actor.id &&
      item.recordId === (requestedRecordId ?? null) &&
      (!requestedDraftId || item.id === requestedDraftId),
  );
  const key = intakeKey(actor.id, draft?.id ?? requestedDraftId ?? requestedRecordId);
  const returnOpportunityId =
    state.access.returnOpportunityOwnerId === actor.id ? state.access.returnOpportunityId : null;
  const meta = state.intakeUi[key] ?? {
    step: 1 as const,
    optedIn: correctionRecord?.optedIn ?? false,
    submission: null,
    returnOpportunityId: requestedRecordId ? null : returnOpportunityId,
  };
  const fields = draft?.fields ?? correctionRecord?.intake ?? blankFields();
  const [error, setError] = useState('');
  const [skillsText, setSkillsText] = useState<string | null>(null);
  const started = useRef(false);

  useEffect(() => {
    if (
      draft ||
      (requestedDraftId && !draft) ||
      started.current ||
      (actor.role === 'creative' && hasRecord && !correctionRecord) ||
      (requestedRecordId && !correctionRecord)
    )
      return;
    started.current = true;
    const initial = correctionRecord
      ? {
          ...correctionRecord.intake,
          skills: [...correctionRecord.intake.skills],
          interests: [...correctionRecord.intake.interests],
          evidence: correctionRecord.intake.evidence.map((item) => ({ ...item })),
        }
      : blankFields();
    if (actor.role === 'coordinator' && !correctionRecord)
      initial.followUp = { kind: 'coordinator_mediated', coordinatorId: actor.id };
    run((data, ctx) =>
      saveDraft(data, ctx, {
        draftId: null,
        recordId: requestedRecordId,
        source: sourceForToday(ctx.at),
        fields: initial,
      }),
    );
  }, [actor, correctionRecord, draft, hasRecord, requestedDraftId, requestedRecordId, run]);

  useEffect(() => {
    if (draft && !state.intakeUi[key]) {
      setIntakeUi(key, {
        step: stepParam >= 1 && stepParam <= 3 ? (stepParam as 1 | 2 | 3) : 1,
        optedIn: correctionRecord?.optedIn ?? false,
        submission: null,
        returnOpportunityId: requestedRecordId ? null : returnOpportunityId,
      });
    }
  }, [correctionRecord, draft, key, requestedRecordId, returnOpportunityId, setIntakeUi, state.intakeUi, stepParam]);

  useEffect(() => {
    if (!requestedFocus) return;
    const target = document.getElementById(INTAKE_FOCUS_TARGETS[requestedFocus] ?? '');
    target?.focus();
    target?.scrollIntoView({ block: 'nearest' });
  }, [draft?.id, requestedFocus, stepParam]);

  const setStep = (step: 1 | 2 | 3) => {
    setIntakeUi(key, { step });
    setError('');
    if (draft)
      navigate(
        `/apply?draftId=${encodeURIComponent(draft.id)}${requestedRecordId ? `&recordId=${encodeURIComponent(requestedRecordId)}` : ''}`,
      );
  };

  const changeFields = (next: IntakeFields) => {
    if (!draft) return;
    const result = run((data, ctx) =>
      saveDraft(data, ctx, {
        draftId: draft.id,
        recordId: requestedRecordId,
        source: draft.source,
        fields: next,
      }),
    );
    if (!result.ok) setError(result.message);
  };

  const focusOrEditField = (field: string) => {
    const target = document.getElementById(INTAKE_FOCUS_TARGETS[field] ?? '');
    if (target) {
      target.focus();
      target.scrollIntoView({ block: 'nearest' });
      return;
    }
    if (draft)
      navigate(
        `/apply?step=${stepForField(field)}&focus=${encodeURIComponent(field)}&draftId=${encodeURIComponent(draft.id)}${requestedRecordId ? `&recordId=${encodeURIComponent(requestedRecordId)}` : ''}`,
      );
  };

  if (actor.role === 'creative' && hasRecord && !correctionRecord) {
    return (
      <section className="public-stack">
        <Notice tone="info">Your record is already with the council. Use its status page to continue.</Notice>
        <Link to="/me">Open your application status</Link>
      </section>
    );
  }
  if (requestedRecordId && !correctionRecord) {
    return (
      <section className="public-stack">
        <Notice tone="warning">That correction draft is not available in this account.</Notice>
        <Link to="/me">Return to your application status</Link>
      </section>
    );
  }
  if (requestedDraftId && !draft) {
    return (
      <section className="public-stack">
        <Notice tone="warning">This draft is not available in this account.</Notice>
        <Link to={actor.role === 'creative' ? '/me' : '/apply'}>
          {actor.role === 'creative' ? 'Open your application status' : 'Return to intake'}
        </Link>
      </section>
    );
  }
  if (!draft) return <p role="status">Preparing your saved draft…</p>;

  const step = stepParam >= 1 && stepParam <= 3 ? (stepParam as 1 | 2 | 3) : meta.step;
  const mode = actor.role === 'coordinator' ? 'assisted' : 'self-service';
  const sourceSite = draft.source.siteId
    ? state.data.sites.find((site) => site.id === draft.source.siteId)?.name
    : null;
  const preflightErrors = intakeValidationErrors(fields).filter((item) => item.field !== 'acknowledged');
  const submitReady = preflightErrors.length === 0;
  const followUpOptions = (
    <fieldset className="intake-fieldset" id="intake-followUp" tabIndex={-1}>
      <legend>How can the council follow up?</legend>
      <label className="choice-row">
        <input
          type="radio"
          name="follow-up"
          checked={fields.followUp.kind === 'own_channel'}
          onChange={() =>
            changeFields({
              ...fields,
              followUp: {
                kind: 'own_channel',
                channelLabel: fields.followUp.kind === 'own_channel' ? fields.followUp.channelLabel : '',
              },
            })
          }
        />{' '}
        Use my own contact route
      </label>
      {fields.followUp.kind === 'own_channel' ? (
        <label className="field-inline">
          Fictional contact label
          <input
            value={fields.followUp.channelLabel}
            onChange={(e) =>
              changeFields({ ...fields, followUp: { kind: 'own_channel', channelLabel: e.target.value } })
            }
            autoComplete="off"
          />
        </label>
      ) : null}
      {actor.role === 'coordinator' ? (
        <>
          <label className="choice-row">
            <input
              type="radio"
              name="follow-up"
              checked={fields.followUp.kind === 'coordinator_mediated'}
              onChange={() =>
                changeFields({ ...fields, followUp: { kind: 'coordinator_mediated', coordinatorId: actor.id } })
              }
            />{' '}
            Coordinator-mediated follow-up
          </label>
          <p className="field-hint">No personal contact channel is needed when the coordinator will follow up.</p>
        </>
      ) : (
        <p className="field-hint">
          If you need a coordinator to help with follow-up,{' '}
          <Link to="/access?mode=help">ask for registration help</Link>.
        </p>
      )}
    </fieldset>
  );

  const navigateToReview = () => {
    setIntakeUi(key, { step: 3 });
    navigate(
      `/apply/review?draftId=${encodeURIComponent(draft.id)}${requestedRecordId ? `&recordId=${encodeURIComponent(requestedRecordId)}` : ''}`,
    );
  };

  return (
    <div className="intake-layout">
      <div className="intake-status-row">
        <StatusBadge label={mode === 'assisted' ? 'Assisted intake' : 'Self-service intake'} tone="neutral" />
        <span>Draft saved as you go</span>
      </div>
      {returnOpportunityId && !requestedRecordId ? (
        <Notice tone="info">
          You started from{' '}
          {state.data.opportunities.find((opportunity) => opportunity.id === returnOpportunityId)?.title ??
            'an opportunity'}
          . You can return after submission.
        </Notice>
      ) : null}
      {mode === 'assisted' ? (
        <Notice tone="info">
          <strong>The creative makes their own choices.</strong>
          <dl className="compact-readback">
            <dt>Source</dt>
            <dd>Coordinator-assisted intake</dd>
            <dt>Site</dt>
            <dd>{sourceSite ?? 'Assigned demo site'}</dd>
            <dt>Coordinator</dt>
            <dd>{actor.id}</dd>
            <dt>Date captured</dt>
            <dd>{draft.source.capturedOn}</dd>
          </dl>
        </Notice>
      ) : null}
      <nav aria-label="Intake steps" className="intake-stepper">
        <ol>
          {(['About you', 'Creative practice', 'Work evidence'] as const).map((label, index) => {
            const n = (index + 1) as 1 | 2 | 3;
            return (
              <li key={label}>
                <button
                  type="button"
                  className={step === n ? 'step-button is-current' : 'step-button'}
                  aria-current={step === n ? 'step' : undefined}
                  onClick={() => setStep(n)}
                >
                  {n}. {label}
                </button>
              </li>
            );
          })}
        </ol>
      </nav>
      {error ? <Notice tone="danger">{error}</Notice> : null}
      {step === 1 ? (
        <section className="public-card">
          <h2>About you</h2>
          <p>Use a name that the council can recognize. Your display name can be a first name or nickname.</p>
          <label className="field-inline" htmlFor="intake-name">
            Name for the council record
            <input
              id="intake-name"
              value={fields.name}
              onChange={(e) => {
                const name = e.target.value;
                changeFields({
                  ...fields,
                  name,
                  displayName: !fields.displayName || fields.displayName === fields.name ? name : fields.displayName,
                });
              }}
              autoComplete="off"
            />
          </label>
          <label className="field-inline" htmlFor="intake-display">
            Display name
            <input
              id="intake-display"
              value={fields.displayName}
              onChange={(e) => changeFields({ ...fields, displayName: e.target.value })}
              autoComplete="off"
            />
          </label>
          {followUpOptions}
          <p>
            <Button onClick={() => setStep(2)}>Continue to creative practice</Button>
          </p>
        </section>
      ) : null}
      {step === 2 ? (
        <section className="public-card">
          <h2>Creative practice</h2>
          <div className="field-inline">
            <label htmlFor="intake-domain">Creative domain</label>
            <select
              id="intake-domain"
              name="domain"
              aria-describedby="intake-domain-help intake-domain-example"
              value={fields.domain}
              onChange={(e) => changeFields({ ...fields, domain: e.target.value, subsector: '' })}
            >
              <option value="">Choose a creative domain</option>
              {CREATIVE_DOMAINS.map((item) => (
                <option key={item}>{item}</option>
              ))}
            </select>
            <span id="intake-domain-help" className="field-hint">
              Choose the main category for your work.
            </span>
            <span id="intake-domain-example" className="field-hint" aria-live="polite">
              {fields.domain ? domainExample(fields.domain) : ''}
            </span>
          </div>
          <div className="field-inline">
            <label htmlFor="intake-subsector">Creative sub-sector</label>
            <select
              id="intake-subsector"
              name="subsector"
              aria-describedby="intake-subsector-help"
              value={fields.subsector}
              onChange={(e) => changeFields({ ...fields, subsector: e.target.value })}
            >
              <option value="">
                {fields.domain ? 'Choose a creative sub-sector' : 'Choose a creative domain first'}
              </option>
              {creativeSubsectorsFor(fields.domain).map((item) => (
                <option key={item}>{item}</option>
              ))}
            </select>
            <span id="intake-subsector-help" className="field-hint">
              Choose the specific area under your domain. This demo list follows RA 11904 Section 3 and is pending
              council confirmation.
            </span>
          </div>
          <div className="field-inline">
            <label htmlFor="intake-practice">Specific creative practice</label>
            <input
              id="intake-practice"
              name="practice"
              aria-describedby="intake-practice-help"
              value={fields.practice}
              onChange={(e) => changeFields({ ...fields, practice: e.target.value })}
              autoComplete="off"
            />
            <span id="intake-practice-help" className="field-hint">
              Describe the work you do in your own words.
            </span>
          </div>
          <label className="field-inline" htmlFor="intake-skills">
            Skills <span className="field-hint">Separate skills with commas.</span>
            <input
              id="intake-skills"
              value={skillsText ?? fields.skills.join(', ')}
              onChange={(e) => {
                const raw = e.target.value;
                setSkillsText(raw);
                changeFields({
                  ...fields,
                  skills: raw
                    .split(',')
                    .map((item) => item.trim())
                    .filter(Boolean),
                });
              }}
              onBlur={() => {
                changeFields({
                  ...fields,
                  skills: (skillsText ?? fields.skills.join(', '))
                    .split(',')
                    .map((item) => item.trim())
                    .filter(Boolean),
                });
                setSkillsText(null);
              }}
              autoComplete="off"
            />
          </label>
          <div className="field-inline">
            <label htmlFor="intake-area">General location</label>
            <select
              id="intake-area"
              name="area"
              aria-describedby="intake-area-help"
              value={fields.area}
              onChange={(e) => changeFields({ ...fields, area: e.target.value })}
            >
              <option value="">Choose a general location</option>
              {fields.area && !AREAS.includes(fields.area) ? <option>{fields.area}</option> : null}
              {AREAS.map((item) => (
                <option key={item}>{item}</option>
              ))}
            </select>
            <span id="intake-area-help" className="field-hint">
              Your barangay, district, or general area. Do not enter a street address.
            </span>
          </div>
          <fieldset className="intake-fieldset">
            <legend>What support interests you?</legend>
            {INTERESTS.map((interest) => (
              <label className="choice-row" key={interest}>
                <input
                  type="checkbox"
                  checked={fields.interests.includes(interest)}
                  onChange={(e) =>
                    changeFields({
                      ...fields,
                      interests: e.target.checked
                        ? [...fields.interests, interest]
                        : fields.interests.filter((item) => item !== interest),
                    })
                  }
                />
                {interest}
              </label>
            ))}
          </fieldset>
          <div className="action-row">
            <Button variant="secondary" onClick={() => setStep(1)}>
              Back
            </Button>
            <Button onClick={() => setStep(3)}>Continue to work evidence</Button>
          </div>
        </section>
      ) : null}
      {step === 3 ? (
        <section className="public-card">
          <h2>Work evidence</h2>
          <p>A polished portfolio or business permit is not required. A short description is enough.</p>
          <div id="intake-evidence" tabIndex={-1}>
            {fields.evidence.map((item, index) => (
              <fieldset className="evidence-item" key={item.id}>
                <legend>Work example {index + 1}</legend>
                <label className="field-inline">
                  Evidence type
                  <select
                    value={item.kind}
                    onChange={(e) =>
                      changeFields({
                        ...fields,
                        evidence: fields.evidence.map((entry) =>
                          entry.id === item.id ? { ...entry, kind: e.target.value as typeof item.kind } : entry,
                        ),
                      })
                    }
                  >
                    <option value="sample">Sample description</option>
                    <option value="link">Link text</option>
                    <option value="assisted_description">Description given in person</option>
                  </select>
                </label>
                <label className="field-inline">
                  Description or link text
                  <textarea
                    rows={3}
                    value={item.text}
                    onChange={(e) =>
                      changeFields({
                        ...fields,
                        evidence: fields.evidence.map((entry) =>
                          entry.id === item.id ? { ...entry, text: e.target.value } : entry,
                        ),
                      })
                    }
                  />
                </label>
                <label className="choice-row">
                  <input
                    type="checkbox"
                    checked={item.publicApproved}
                    onChange={(e) =>
                      changeFields({
                        ...fields,
                        evidence: fields.evidence.map((entry) =>
                          entry.id === item.id ? { ...entry, publicApproved: e.target.checked } : entry,
                        ),
                      })
                    }
                  />{' '}
                  OK to show publicly if I choose a public listing
                </label>
                <Button
                  variant="quiet"
                  onClick={() =>
                    changeFields({ ...fields, evidence: fields.evidence.filter((entry) => entry.id !== item.id) })
                  }
                >
                  Remove this work example
                </Button>
              </fieldset>
            ))}
          </div>
          <Button
            variant="secondary"
            onClick={() => {
              const max = fields.evidence.reduce(
                (current, item) => Math.max(current, Number(item.id.match(/(\d+)$/)?.[1] ?? 0)),
                0,
              );
              changeFields({
                ...fields,
                evidence: [
                  ...fields.evidence,
                  { id: `evidence-${max + 1}`, kind: 'sample', text: '', publicApproved: false },
                ],
              });
            }}
          >
            Add a work example
          </Button>
          {preflightErrors.length ? (
            <div className="field-hint">
              <p>Complete these required items before moving to review:</p>
              <ul>
                {preflightErrors.map((item) => (
                  <li key={item.field}>
                    <button type="button" className="text-button" onClick={() => focusOrEditField(item.field)}>
                      {item.message}
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          ) : null}
          <div className="action-row">
            <Button variant="secondary" onClick={() => setStep(2)}>
              Back
            </Button>
            <Button disabled={!submitReady} onClick={navigateToReview}>
              Review and privacy choices
            </Button>
          </div>
        </section>
      ) : null}
      {returnOpportunityId && !requestedRecordId ? (
        <p>
          <Link to={`/opportunities/${returnOpportunityId}`}>Return to the opportunity you started from</Link>
        </p>
      ) : null}
    </div>
  );
}
