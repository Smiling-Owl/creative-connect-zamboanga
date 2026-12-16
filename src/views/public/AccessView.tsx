import { useEffect, useState } from 'react';
import { Link, useLocation, useNavigate } from 'react-router';
import { Button, Notice, Simulated } from '../../components/ui';
import { claimRecord } from '../../domain/account';
import { saveDraft } from '../../domain/drafts';
import { PERSONAS } from '../../fixtures/personas';
import { useDemo } from '../../state/store';
import { HELP_ROUTE } from './publicCopy';

export function Access() {
  const { search, pathname } = useLocation();
  const navigate = useNavigate();
  const { state, setPersona, setAccess, run, actor } = useDemo();
  const params = new URLSearchParams(search);
  const mode = params.get('mode') ?? 'signin';
  const returnTo = params.get('returnTo') ?? '';
  const hasReturnTo = params.has('returnTo');
  const returnOpportunityId =
    state.data.opportunities.find((opportunity) => returnTo === `/opportunities/${opportunity.id}`)?.id ?? null;
  const returnToHref = returnOpportunityId ? `/opportunities/${returnOpportunityId}` : null;
  useEffect(() => {
    if (hasReturnTo)
      setAccess({ returnOpportunityId, returnOpportunityOwnerId: actor.role === 'creative' ? actor.id : null });
  }, [actor.id, actor.role, hasReturnTo, returnOpportunityId, setAccess]);
  const [contact, setContact] = useState(state.access.signupContact);
  const [code, setCode] = useState('INV-DEMO-DANI');
  const [verificationCode, setVerificationCode] = useState('');
  const [feedback, setFeedback] = useState('');
  const [staff, setStaff] = useState('coord-a');
  const [claimPersona, setClaimPersona] = useState(
    actor.role === 'creative' ? (actor.id === 'person-mika' ? 'mika' : 'jun') : 'jun',
  );
  const goMode = (next: string) =>
    navigate(`${pathname}?mode=${next}${returnToHref ? `&returnTo=${encodeURIComponent(returnToHref)}` : ''}`);
  const creatives = PERSONAS.filter((p) => p.actor.role === 'creative');
  const staffers = PERSONAS.filter((p) => p.actor.role === 'coordinator' || p.actor.role === 'council');
  const claim = () => {
    const target = PERSONAS.find((p) => p.id === claimPersona)!;
    setPersona(target.id);
    const result = run((data, ctx) => claimRecord(data, ctx, { code }));
    setFeedback(
      result.ok ? `This demo links the existing record ${result.id}. No new record was created.` : result.message,
    );
    if (result.ok) navigate('/me');
  };
  const signup = () => {
    setAccess({ signupContact: contact, signupStatus: 'verification_pending' });
    goMode('verify');
  };
  const complete = () => {
    const target = PERSONAS.find((p) => p.id === 'jun')!;
    setPersona(target.id);
    const draft = state.data.drafts.find((item) => item.ownerId === 'person-jun' && item.recordId === null);
    if (draft) {
      const result = run((data, ctx) =>
        saveDraft(data, ctx, {
          draftId: draft.id,
          recordId: null,
          source: draft.source,
          fields: { ...draft.fields, followUp: { kind: 'own_channel', channelLabel: contact } },
        }),
      );
      if (!result.ok) setFeedback(result.message);
    }
    const opportunityId =
      returnOpportunityId ??
      (!hasReturnTo && state.access.returnOpportunityOwnerId === target.actor.id
        ? state.access.returnOpportunityId
        : null);
    setAccess({
      signupContact: contact,
      signupStatus: 'verified',
      returnOpportunityId: opportunityId,
      returnOpportunityOwnerId: opportunityId ? target.actor.id : null,
    });
    navigate(opportunityId ? `/apply?returnTo=${encodeURIComponent(opportunityId)}` : '/apply');
  };
  return (
    <div className="public-stack">
      <Simulated>no credentials are processed or sent. Values stay in this browser demo.</Simulated>
      {mode === 'help' ? (
        <section className="public-card">
          <h2>Get help registering</h2>
          <p>{HELP_ROUTE}</p>
          <p>These sites are fictional. Ask the council to confirm a real help route.</p>
          {returnToHref ? (
            <p>
              <Link to={returnToHref}>Return to the opportunity you came from</Link>
            </p>
          ) : null}
          <Link to="/access">Back to account access</Link>
        </section>
      ) : null}
      {mode === 'signin' ? (
        <section className="public-card">
          <h2>Choose a demo account</h2>
          <p>Signing in is represented by choosing a fictional persona. No password is requested.</p>
          <div className="card-list">
            {creatives.map((p) => (
              <Button
                key={p.id}
                variant="secondary"
                onClick={() => {
                  setPersona(p.id);
                  navigate('/me');
                }}
              >
                {p.label}
              </Button>
            ))}
          </div>
          <div className="action-row">
            <Button variant="quiet" onClick={() => goMode('signup')}>
              Create a creative account
            </Button>
            <Button variant="quiet" onClick={() => goMode('claim')}>
              Claim an invited record
            </Button>
            <Button variant="quiet" onClick={() => goMode('staff')}>
              Accept a staff invitation
            </Button>
            <Link to="/access/recover">Recover access</Link>
          </div>
        </section>
      ) : null}
      {mode === 'signup' ? (
        <section className="public-card">
          <h2>Create a creative account</h2>
          <p>This fictional contact is prefilled for the demo. No real address is needed.</p>
          <label className="field-inline">
            Demo contact
            <input
              type="email"
              value={contact}
              onChange={(e) => {
                setContact(e.target.value);
                setAccess({ signupContact: e.target.value });
              }}
              autoComplete="off"
            />
          </label>
          <Button onClick={signup}>Continue to simulated verification</Button>
          <p>
            Already have a record?{' '}
            <button className="text-button" onClick={() => goMode('claim')}>
              Claim it with an invitation
            </button>
          </p>
        </section>
      ) : null}
      {mode === 'verify' ? (
        <section className="public-card">
          <h2>Verify this demo contact</h2>
          <Notice tone="info">
            A code would be sent to the fictional contact. Nothing is sent. Use the demo code 000000.
          </Notice>
          <label className="field-inline">
            Simulated code
            <input
              inputMode="numeric"
              autoComplete="off"
              value={verificationCode}
              onChange={(e) => setVerificationCode(e.target.value)}
            />
          </label>
          <Button disabled={verificationCode !== '000000'} onClick={complete}>
            Complete demo verification and continue
          </Button>
        </section>
      ) : null}
      {mode === 'claim' ? (
        <section className="public-card">
          <h2>Claim an existing record</h2>
          <p>This invitation links the record to your demo account. It never creates another record.</p>
          <p>Demo invitation for Dani (fictional): INV-DEMO-DANI</p>
          <label className="field-inline">
            Fictional creative account
            <select value={claimPersona} onChange={(event) => setClaimPersona(event.target.value)}>
              {creatives
                .filter((persona) => ['mika', 'jun'].includes(persona.id))
                .map((persona) => (
                  <option key={persona.id} value={persona.id}>
                    {persona.label}
                  </option>
                ))}
            </select>
          </label>
          <label className="field-inline">
            Invitation code
            <input value={code} onChange={(e) => setCode(e.target.value)} autoComplete="off" />
          </label>
          <Button onClick={claim}>Link existing record</Button>
          {feedback ? (
            <p role="status">
              {feedback} {feedback.includes('already linked') ? <Link to="/access/recover">Recover access</Link> : null}
            </p>
          ) : null}
        </section>
      ) : null}
      {mode === 'staff' ? (
        <section className="public-card">
          <h2>Accept a staff invitation</h2>
          <p>Choose the fictional role represented by this invitation.</p>
          <label className="field-inline">
            Invitation role
            <select value={staff} onChange={(e) => setStaff(e.target.value)}>
              {staffers.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.label}
                </option>
              ))}
            </select>
          </label>
          <Button
            onClick={() => {
              setPersona(staff);
              navigate(staff === 'council' ? '/council' : '/coordinator');
            }}
          >
            Accept simulated invitation
          </Button>
        </section>
      ) : null}
      {feedback && mode !== 'claim' ? <p role="status">{feedback}</p> : null}
      {actor.role === 'creative' && mode === 'signin' ? (
        <p>
          <Link to="/me">Open your creative home</Link>
        </p>
      ) : null}
    </div>
  );
}
