import { useEffect, useRef, useState } from 'react';
import { Link, useLocation, useNavigate } from 'react-router';
import { Button, Notice, Simulated, StatusBadge } from '../../components/ui';
import { coordinatorWorkspace, noticesFor } from '../../domain/selectors';
import { resolveConflict, syncQueue } from '../../domain/queue';
import { APPLICATION_LABEL, DEVICE_NOT_RECEIVED_LABEL } from '../../labels';
import { NotificationList } from '../../components/NotificationList';
import { useDemo } from '../../state/store';
import { QueueCard } from './QueueCard';

export function CoordinatorWorkspace() {
  const { state, actor, run, setOnline } = useDemo();
  const location = useLocation();
  const navigate = useNavigate();
  const workspace = coordinatorWorkspace(state.data, actor);
  const [query, setQuery] = useState('');
  const [searched, setSearched] = useState(false);
  const [sendingId, setSendingId] = useState<string | null>(null);
  const [feedback, setFeedback] = useState('');
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const settingsRef = useRef(state.settings);
  const syncActor = useRef(actor.id);
  const syncEpoch = useRef(0);
  useEffect(() => {
    settingsRef.current = state.settings;
  }, [state.settings]);
  useEffect(() => {
    if (syncActor.current === actor.id) return;
    syncActor.current = actor.id;
    syncEpoch.current += 1;
    if (timer.current) clearTimeout(timer.current);
    timer.current = null;
    setSendingId(null);
    setFeedback('Sync paused because the coordinator persona changed. The item remains in this device queue.');
  }, [actor.id]);
  const notices = noticesFor(state.data, actor, 5);
  const followupRecords = workspace.records.filter(
    (record) =>
      record.intake.followUp.kind === 'coordinator_mediated' ||
      state.data.referrals.some((referral) => referral.recordId === record.id && referral.state === 'offered'),
  );
  const normalizedQuery = query.trim().toLocaleLowerCase();
  const matches = normalizedQuery
    ? workspace.records.filter((record) =>
        `${record.intake.displayName} ${record.intake.name} ${record.application.reference}`
          .toLocaleLowerCase()
          .includes(normalizedQuery),
      )
    : [];

  useEffect(
    () => () => {
      syncEpoch.current += 1;
      if (timer.current) clearTimeout(timer.current);
      timer.current = null;
    },
    [],
  );

  const sendNext = (itemId?: string, continueQueue = false, allowResolved = false) => {
    if (!state.settings.online || sendingId) return;
    const next = workspace.queue.find((item) =>
      itemId
        ? item.id === itemId && (item.status === 'waiting' || item.status === 'failed' || allowResolved)
        : item.status === 'waiting',
    );
    if (!next) {
      setFeedback('There are no waiting items to send.');
      return;
    }
    const sendActor = actor.id;
    const sendEpoch = ++syncEpoch.current;
    setSendingId(next.id);
    setFeedback(`Sending ${next.deviceRef}…`);
    timer.current = setTimeout(() => {
      if (sendEpoch !== syncEpoch.current || syncActor.current !== sendActor) return;
      timer.current = null;
      if (!settingsRef.current.online) {
        setSendingId(null);
        setFeedback('Connection changed before receipt. The item is still waiting on this device.');
        return;
      }
      const result = run((data, ctx) => syncQueue(data, ctx, { itemId: next.id }));
      setSendingId(null);
      if (!result.ok) {
        setFeedback(result.message);
        return;
      }
      const attempted = result.data.queue.find((item) => item.id === next.id);
      if (attempted?.status === 'failed') {
        setFeedback('Sending failed. Nothing was received; retry this item when connected.');
        return;
      }
      if (attempted?.status === 'conflict') {
        setFeedback(
          'Needs attention — the council record changed since this was queued. Review the comparison before resubmitting.',
        );
        return;
      }
      if (attempted?.status !== 'delivered') {
        setFeedback('The council has not confirmed receipt. Check this item in the device queue.');
        return;
      }
      if (!continueQueue) {
        setFeedback('This item was received by the council.');
        return;
      }
      const further = result.data.queue.find((item) => item.coordinatorId === actor.id && item.status === 'waiting');
      if (further) sendNext(further.id, true);
      else setFeedback('All waiting items were sent.');
    }, 300);
  };

  return (
    <div className="coordinator-stack">
      <div className="coordinator-summary">
        <div>
          <p className="eyebrow">Assigned site</p>
          <strong>{state.data.sites.find((site) => site.id === actor.siteId)?.name ?? 'No site assigned'}</strong>
        </div>
        <StatusBadge
          label={state.settings.online ? 'Connected — demo setting' : 'Offline — demo setting'}
          tone={state.settings.online ? 'success' : 'warning'}
        />
        <Button
          variant="secondary"
          onClick={() => setOnline(!state.settings.online)}
          aria-pressed={!state.settings.online}
        >
          {state.settings.online ? 'Go offline' : 'Connect'}
        </Button>
      </div>
      <Simulated>
        device storage and connectivity are simulated in this browser. A queued item is not visible to the council until
        receipt is confirmed.
      </Simulated>
      <section className="public-card" aria-labelledby="search-records-title">
        <h2 id="search-records-title">Search existing records before adding</h2>
        <form
          className="coordinator-search"
          onSubmit={(event) => {
            event.preventDefault();
            setSearched(true);
          }}
        >
          <label className="field-inline" htmlFor="assigned-search">
            Name or council reference
            <input
              id="assigned-search"
              value={query}
              onChange={(event) => {
                setQuery(event.target.value);
                setSearched(false);
              }}
            />
          </label>
          <Button type="submit" variant="secondary">
            Search assigned records
          </Button>
        </form>
        {!state.settings.online ? (
          <Notice tone="warning">
            Duplicate check pending — will run when received. Search is limited to records assigned to this site.
          </Notice>
        ) : null}
        {searched ? (
          matches.length ? (
            <ul className="coordinator-record-list">
              {matches.map((record) => (
                <li key={record.id}>
                  <Link to={`/coordinator/records/${record.id}`}>{record.intake.displayName}</Link>
                  <span>{record.application.reference}</span>
                  <StatusBadge
                    label={APPLICATION_LABEL[record.application.state].label}
                    tone={APPLICATION_LABEL[record.application.state].tone}
                  />
                </li>
              ))}
            </ul>
          ) : (
            <p>No assigned record matches this search.</p>
          )
        ) : (
          <p className="muted">Search runs only against this coordinator’s assigned site.</p>
        )}
        <Button disabled={!searched || matches.length > 0} onClick={() => navigate('/apply')}>
          Add creative
        </Button>
        {matches.length > 0 ? (
          <p className="muted">Open the matching assigned record before starting another intake.</p>
        ) : null}
        {!state.settings.online ? (
          <p className="muted">
            You can capture offline after searching. Any duplicate check beyond this assigned site is pending until
            receipt.
          </p>
        ) : null}
      </section>

      <div className="coordinator-columns">
        <section className="public-card">
          <h2>Assigned records</h2>
          {workspace.records.length ? (
            <ul className="coordinator-record-list">
              {workspace.records.map((record) => (
                <li key={record.id}>
                  <Link to={`/coordinator/records/${record.id}`}>{record.intake.displayName}</Link>
                  <span>{record.application.reference}</span>
                  <StatusBadge
                    label={APPLICATION_LABEL[record.application.state].label}
                    tone={APPLICATION_LABEL[record.application.state].tone}
                  />
                </li>
              ))}
            </ul>
          ) : (
            <p>No received records are assigned to this site.</p>
          )}
        </section>
        <section className="public-card">
          <h2>Your drafts</h2>
          {workspace.drafts.length ? (
            <ul className="coordinator-record-list">
              {workspace.drafts.map((draft) => (
                <li key={draft.id}>
                  <div>
                    <strong>{draft.fields.displayName || 'Unnamed draft'}</strong>
                    <small>
                      {draft.recordId ? 'Correction draft' : 'Assisted intake draft'} · saved{' '}
                      {draft.updatedAt.slice(0, 10)}
                    </small>
                  </div>
                  <Link
                    to={`/apply?draftId=${encodeURIComponent(draft.id)}${draft.recordId ? `&recordId=${encodeURIComponent(draft.recordId)}` : ''}`}
                  >
                    Resume draft
                  </Link>
                </li>
              ))}
            </ul>
          ) : (
            <p>No saved drafts.</p>
          )}
        </section>
      </div>

      <section className="public-card" aria-labelledby="device-queue-title">
        <div className="coordinator-section-heading">
          <div>
            <h2 id="device-queue-title">Device queue</h2>
            <p>Waiting, sending, failed and received items on this coordinator device.</p>
          </div>
          <Button
            disabled={
              !state.settings.online || sendingId !== null || !workspace.queue.some((item) => item.status === 'waiting')
            }
            onClick={() => sendNext(undefined, true)}
          >
            Sync now
          </Button>
        </div>
        <p className="device-count">
          <strong>{workspace.notReceived}</strong> {workspace.notReceived === 1 ? 'item' : 'items'}{' '}
          {DEVICE_NOT_RECEIVED_LABEL}. Only this device lists them; council totals do not include them.
        </p>
        {feedback ? (
          <p role="status" aria-live="polite">
            {feedback}
          </p>
        ) : null}
        {workspace.queue.length ? (
          <div className="queue-list">
            {[...workspace.queue]
              .sort((a, b) => a.queuedAt.localeCompare(b.queuedAt))
              .map((item) => (
                <QueueCard
                  key={item.id}
                  item={item}
                  sending={item.id === sendingId}
                  online={state.settings.online}
                  onRetry={() => sendNext(item.id)}
                  onConflict={(action) => {
                    const result = run((data, ctx) => resolveConflict(data, ctx, { itemId: item.id, action }));
                    if (!result.ok) {
                      setFeedback(result.message);
                      return;
                    }
                    if (action === 'resubmit') {
                      setFeedback('Reviewed change. Resubmitting the same record and device reference.');
                      sendNext(item.id, false, true);
                    } else setFeedback('Queued change discarded. The council record was not changed.');
                  }}
                />
              ))}
          </div>
        ) : (
          <p>No items are queued on this device.</p>
        )}
      </section>

      <section className="public-card" id="coordinator-followups" aria-labelledby="followups-title">
        <h2 id="followups-title">Assigned follow-ups</h2>
        {location.search.includes('tab=followups') ? (
          <p>Showing assigned records with coordinator-mediated follow-up or an offer awaiting response.</p>
        ) : (
          <p>Follow-up tasks for records assigned to this site.</p>
        )}
        {followupRecords.length ? (
          <ul className="coordinator-record-list">
            {followupRecords.map((record) => (
              <li key={record.id}>
                <Link to={`/coordinator/records/${record.id}`}>{record.intake.displayName}</Link>
                <span>
                  {record.intake.followUp.kind === 'coordinator_mediated'
                    ? 'Coordinator-mediated'
                    : 'Offer awaiting response'}
                </span>
              </li>
            ))}
          </ul>
        ) : (
          <p>No assigned follow-ups.</p>
        )}
      </section>
      <NotificationList notices={notices} />
    </div>
  );
}
