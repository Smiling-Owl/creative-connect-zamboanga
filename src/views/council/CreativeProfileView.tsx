import { useRef, useState } from 'react';
import { Link } from 'react-router';
import { PublicProfileCard } from '../../components/PublicProfileCard';
import { focusProfileField, ProfileFieldsEditor } from '../../components/ProfileFieldsEditor';
import { Button, Notice, StatusBadge } from '../../components/ui';
import { LISTING_LABEL, UPDATE_PENDING_LABEL } from '../../labels';
import { editProfile, intakeValidationErrors } from '../../domain/application';
import { openCase } from '../../domain/cases';
import { creativeView } from '../../domain/selectors';
import { projectPublicIntake } from '../../domain/publicProfile';
import { setListing } from '../../domain/visibility';
import type { CaseKind, IntakeFields } from '../../domain/types';
import { demoTime, useDemo } from '../../state/store';
import { caseLabel } from './caseLabel';

export function CreativeProfileView() {
  const { state, actor, run } = useDemo();
  const view = creativeView(state.data, actor.id);
  const record = view.record;
  const [fields, setFields] = useState<IntakeFields | null>(record ? structuredClone(record.intake) : null);
  const [formErrors, setFormErrors] = useState<{ field: string; message: string }[]>([]);
  const [message, setMessage] = useState('');
  const [reason, setReason] = useState('');
  const requestReasonInput = useRef<HTMLTextAreaElement | null>(null);
  if (!record)
    return (
      <section className="public-card">
        <h2>Profile editor unavailable</h2>
        <p>Your personal profile editor is available after an existing record is linked to your account.</p>
        <Link to="/me">Open your status</Link>
      </section>
    );
  if (record.application.state !== 'verified')
    return (
      <section className="public-card">
        <h2>Profile editor unavailable</h2>
        <p>
          Your record is still in council review. Use the reason on your home page if the council requested changes.
        </p>
        <Link to="/me">Open your status</Link>
      </section>
    );
  const current = fields ?? record.intake;
  const change = (updated: IntakeFields) => {
    setFields(updated);
    setFormErrors([]);
  };
  const save = () => {
    if (!fields) return;
    const updated = {
      ...fields,
      skills: fields.skills.map((item) => item.trim()).filter(Boolean),
      interests: fields.interests.map((item) => item.trim()).filter(Boolean),
    };
    const validation = intakeValidationErrors(updated);
    if (validation.length) {
      setFormErrors(validation);
      focusProfileField(validation[0]!.field);
      return;
    }
    setFormErrors([]);
    const result = run((data, ctx) => editProfile(data, ctx, { recordId: record.id, fields: updated }));
    setMessage(
      result.ok
        ? 'Profile saved. Membership remains verified; reviewed changes wait for council approval.'
        : result.message,
    );
  };
  const listing = view.listing;
  const old = Date.parse(demoTime(state.clock)) - Date.parse(record.lastConfirmed) >= 90 * 24 * 60 * 60 * 1000;
  const correctionOpen = state.data.cases.some(
    (item) => item.recordId === record.id && item.kind === 'profile_correction' && item.state === 'open',
  );
  const withdrawalOpen = state.data.cases.some(
    (item) => item.recordId === record.id && item.kind === 'withdrawal' && item.state === 'open',
  );
  const ownCases = state.data.cases.filter((item) => item.recordId === record.id);
  const request = (kind: CaseKind) => {
    if (!reason.trim()) {
      setMessage('Add a reason before sending this request.');
      requestReasonInput.current?.focus();
      return;
    }
    const result = run((data, ctx) => openCase(data, ctx, { kind, recordId: record.id, reason }));
    setMessage(result.ok ? 'Your request is recorded for the council.' : result.message);
    if (result.ok) setReason('');
  };
  const previewFields = {
    ...current,
    skills: current.skills.map((item) => item.trim()).filter(Boolean),
    interests: current.interests.map((item) => item.trim()).filter(Boolean),
  };
  const preview = projectPublicIntake(record.id, previewFields, record.lastConfirmed);
  const previewIsDraft =
    listing !== 'listed' ||
    record.application.updatePending ||
    JSON.stringify(previewFields) !== JSON.stringify(record.intake);
  return (
    <div className="public-stack">
      <section className="public-card">
        <h2>Profile and listing status</h2>
        <p>
          <StatusBadge label={LISTING_LABEL[listing!].label} tone={LISTING_LABEL[listing!].tone} />
        </p>
        {record.application.updatePending ? (
          <p>
            <StatusBadge label={UPDATE_PENDING_LABEL.label} tone={UPDATE_PENDING_LABEL.tone} />
            {record.application.updateReason ? ` ${record.application.updateReason}` : ''}
          </p>
        ) : null}
        <p>
          Last confirmed {record.lastConfirmed.slice(0, 10)}.
          {old
            ? ' Refresh prompt: this profile is over the 90-day demo reminder interval. Review it when convenient.'
            : ''}
        </p>
        <label className="choice-row">
          <input
            type="checkbox"
            checked={record.optedIn}
            disabled={withdrawalOpen && !record.optedIn}
            onChange={(event) => {
              const result = run((data, ctx) =>
                setListing(data, ctx, { recordId: record.id, optedIn: event.target.checked }),
              );
              setMessage(
                result.ok
                  ? event.target.checked
                    ? 'Listing choice saved. Changed public content may wait for council review.'
                    : 'Your profile is no longer listed.'
                  : result.message,
              );
            }}
          />{' '}
          I want my profile considered for the public directory
        </label>
        <p>Turning listing off takes effect immediately. Membership and support eligibility stay separate.</p>
        {withdrawalOpen ? (
          <p>A withdrawal request is waiting for the council. Listing cannot be turned back on until it is resolved.</p>
        ) : null}
      </section>
      <ProfileFieldsEditor fields={current} onChange={change} errors={formErrors} />
      <div className="action-row">
        <Button onClick={save}>Save profile changes</Button>
      </div>
      <section className="public-card">
        <h2>Public profile preview</h2>
        <p>
          This is how your profile could look in the directory. It shows only the details you have chosen for public
          display; private contact details, support interests, and work examples you have not marked for public display
          are left out.
        </p>
        <PublicProfileCard profile={preview} eyebrow="Your preview" draftPreview={previewIsDraft} />
      </section>
      <section className="public-card">
        <h2>Ask the council for help</h2>
        <label className="field-inline">
          Reason for your request
          <textarea
            ref={requestReasonInput}
            rows={3}
            value={reason}
            onChange={(event) => setReason(event.target.value)}
          />
        </label>
        <div className="action-row">
          <Button variant="secondary" disabled={correctionOpen} onClick={() => request('profile_correction')}>
            Request a correction
          </Button>
          <Button variant="danger" disabled={withdrawalOpen} onClick={() => request('withdrawal')}>
            Request withdrawal
          </Button>
        </div>
        {correctionOpen ? <p>A correction request is waiting for the council.</p> : null}
        {withdrawalOpen ? (
          <Notice tone="warning">
            Your profile is removed from public listing while the council reviews this request.
          </Notice>
        ) : null}
        {message ? <p role="status">{message}</p> : null}
      </section>
      <section className="public-card">
        <h2>Your requests to the council</h2>
        {ownCases.length ? (
          <ol className="timeline-list">
            {ownCases
              .slice()
              .reverse()
              .map((item) => (
                <li key={item.id}>
                  <strong>
                    {caseLabel(item.kind)} · {item.state === 'open' ? 'Waiting for council' : 'Resolved'}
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
        ) : (
          <p>No requests have been sent.</p>
        )}
      </section>
    </div>
  );
}
