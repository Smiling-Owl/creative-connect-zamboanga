import { useState } from 'react';
import { Link, useLocation, useNavigate } from 'react-router';
import { Button, Notice, Simulated } from '../../components/ui';
import { useDemo } from '../../state/store';
import { HELP_ROUTE } from './publicCopy';

export function Recovery() {
  const { search } = useLocation();
  const navigate = useNavigate();
  const params = new URLSearchParams(search);
  const { state, setAccess } = useDemo();
  const recoveryState =
    params.get('state') === 'expired' || params.get('state') === 'help' ? params.get('state') : state.access.recovery;
  const [contact, setContact] = useState('jun@example.invalid');
  return (
    <div className="public-stack">
      <Simulated>no credentials are processed or sent.</Simulated>
      <section className="public-card">
        <h2>
          {recoveryState === 'expired'
            ? 'This recovery link has expired'
            : recoveryState === 'help'
              ? 'Ask for help with access'
              : 'Recover access'}
        </h2>
        {recoveryState === 'expired' ? (
          <>
            <p>The link is no longer active. You can request a new simulated link.</p>
            <Button
              onClick={() => {
                setAccess({ recovery: 'idle' });
                navigate('/access/recover', { replace: true });
              }}
            >
              Request a new link
            </Button>
          </>
        ) : recoveryState === 'help' ? (
          <>
            <p>{HELP_ROUTE}</p>
            <p>
              A coordinator can help you check whether you already have a record. They cannot change your consent or
              review outcome.
            </p>
          </>
        ) : (
          <>
            <p>Enter the fictional contact on your demo account. No code is sent.</p>
            <label className="field-inline">
              Demo contact
              <input type="email" autoComplete="off" value={contact} onChange={(e) => setContact(e.target.value)} />
            </label>
            <Button onClick={() => setAccess({ recovery: 'code_requested' })}>Show recovery instructions</Button>
            {recoveryState === 'code_requested' ? (
              <Notice tone="success">
                A code would be sent to the verified route. Nothing is sent in this prototype.
              </Notice>
            ) : null}
          </>
        )}
        <div className="action-row">
          <button
            className="text-button"
            onClick={() => {
              setAccess({ recovery: 'expired' });
              navigate('/access/recover', { replace: true });
            }}
          >
            Show expired-link state
          </button>
          <button
            className="text-button"
            onClick={() => {
              setAccess({ recovery: 'help' });
              navigate('/access/recover', { replace: true });
            }}
          >
            I cannot access that contact
          </button>
          <Link to="/access">Back to account access</Link>
        </div>
      </section>
    </div>
  );
}
