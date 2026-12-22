<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type AppState, type CreativeRecordDetail } from '../lib/api';
  import { auth } from '../lib/auth.svelte';
  import { buildConflictDiff, type ConflictDiffRow } from '../lib/conflictDiff';
  import { intakeDraft } from '../lib/intakeDraft.svelte';
  import { offlineQueue, type QueueItemStatus } from '../lib/offlineQueue.svelte';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge, { type BadgeTone } from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';
  import NotificationList from '../components/NotificationList.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  let records = $state<CreativeRecordDetail[]>([]);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);
  let searchQuery = $state('');
  let statusFilter = $state('');
  let isOnline = $state(typeof navigator !== 'undefined' ? navigator.onLine : true);
  let syncNotice = $state<string | null>(null);

  function appStateBadge(state: AppState): { label: string; tone: BadgeTone } {
    switch (state) {
      case 'received':
        return { label: 'Received by the council', tone: 'info' };
      case 'under_review':
        return { label: 'Under council review', tone: 'info' };
      case 'changes_requested':
        return { label: 'Changes requested', tone: 'warning' };
      case 'verified':
        return { label: 'Verified member', tone: 'success' };
      case 'declined':
        return { label: 'Declined', tone: 'danger' };
    }
  }

  function queueStatusBadge(status: QueueItemStatus): { label: string; tone: BadgeTone } {
    switch (status) {
      case 'waiting':
        return {
          label: 'Queued on this device — the council has not received it',
          tone: 'warning',
        };
      case 'sending':
        return { label: 'Sending…', tone: 'info' };
      case 'failed':
        return { label: 'Sending failed — retry when connected', tone: 'danger' };
      case 'conflict':
        return { label: 'Needs attention — the council record changed', tone: 'danger' };
      case 'delivered':
        return { label: 'Delivered to council', tone: 'success' };
    }
  }

  const queueEntries = $derived(
    offlineQueue.items.map((item) => ({
      item,
      badge: queueStatusBadge(item.status),
      diffRows:
        item.status === 'conflict' && item.serverSnapshot
          ? buildConflictDiff(item.payload, item.serverSnapshot)
          : ([] as ConflictDiffRow[]),
    })),
  );

  const recordEntries = $derived(
    records.map((rec) => ({
      rec,
      badge: appStateBadge(rec.appState),
    })),
  );

  const pendingCount = $derived(
    offlineQueue.items.filter((item) => item.status === 'waiting' || item.status === 'failed')
      .length,
  );
  const deliveredCount = $derived(
    offlineQueue.items.filter((item) => item.status === 'delivered').length,
  );

  async function loadRecords() {
    loading = true;
    errorMessage = null;
    try {
      records = await api.coordinatorRecords({
        q: searchQuery.trim() || undefined,
        status: statusFilter || undefined,
      });
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to reach the server to load assigned-site records.';
    } finally {
      loading = false;
    }
  }

  function handleSearch(event: SubmitEvent) {
    event.preventDefault();
    void loadRecords();
  }

  function startAssistedIntake() {
    intakeDraft.reset();
    intakeDraft.data.followupMode = 'coordinator_mediated';
    onNavigate('/apply');
  }

  async function handleSyncAll() {
    syncNotice = null;
    await offlineQueue.syncAll();
    syncNotice = 'Device queue sync finished.';
    await loadRecords();
  }

  async function handleRetry(id: string) {
    syncNotice = null;
    await offlineQueue.retryItem(id);
    await loadRecords();
  }

  async function handleResolveConflict(id: string) {
    syncNotice = null;
    await offlineQueue.resolveConflictResubmit(id);
    syncNotice = 'Resubmitted over the latest server version.';
    await loadRecords();
  }

  function handleOnline() {
    isOnline = true;
  }

  function handleOffline() {
    isOnline = false;
  }

  onMount(() => {
    if (auth.user) {
      void offlineQueue.load(auth.user.id);
    }
    void loadRecords();
  });
</script>

<svelte:window ononline={handleOnline} onoffline={handleOffline} />

<section class="coordinator-stack" aria-labelledby="coord-heading">
  <header class="page-header">
    <p class="view-id">F01</p>
    <h1 id="coord-heading">Coordinator workspace</h1>
    <p class="lead">
      Manage assisted creative records scoped to your assigned site and sync encrypted offline submissions.
    </p>
  </header>

  <div class="coordinator-summary">
    <div>
      <p>
        <strong>{auth.user?.displayName ?? 'Coordinator'}</strong>
        {auth.user?.siteId ? ` · Site ${auth.user.siteId}` : ''}
      </p>
      <p class="muted">
        Connection: <strong>{isOnline ? 'Online' : 'Offline'}</strong> · Device queue:
        {offlineQueue.items.length} {offlineQueue.items.length === 1 ? 'item' : 'items'}
      </p>
    </div>
    <div class="action-row">
      <button type="button" class="btn btn-primary" onclick={startAssistedIntake}>
        Start assisted intake
      </button>
    </div>
  </div>

  {#if offlineQueue.storageNotice}
    <Notice tone="warning" title="Offline storage notice">
      <p>{offlineQueue.storageNotice}</p>
    </Notice>
  {/if}

  {#if syncNotice}
    <Notice tone="info" title={syncNotice} />
  {/if}

  <section class="public-card" aria-labelledby="queue-heading">
    <div class="coordinator-section-heading">
      <div>
        <h2 id="queue-heading">Encrypted device queue</h2>
        <p class="muted">
          Items queued while offline stay encrypted on this device and are wiped automatically when you sign out.
        </p>
      </div>
      <div class="action-row">
        <button
          type="button"
          class="btn btn-primary"
          disabled={offlineQueue.syncing || pendingCount === 0}
          onclick={() => void handleSyncAll()}
        >
          {offlineQueue.syncing ? 'Syncing…' : `Sync all (${pendingCount})`}
        </button>
        {#if deliveredCount > 0}
          <button
            type="button"
            class="btn btn-secondary"
            onclick={() => void offlineQueue.clearDelivered()}
          >
            Clear delivered ({deliveredCount})
          </button>
        {/if}
      </div>
    </div>

    {#if queueEntries.length === 0}
      <EmptyState
        title="No items queued on this device."
        body="Submissions created while offline are encrypted locally and appear here until synced."
      />
    {:else}
      <div class="queue-list">
        {#each queueEntries as { item, badge, diffRows } (item.id)}
          <article class="queue-item">
            <div class="queue-title">
              <div>
                <h3>
                  {item.localRef} · {item.payload.displayName}
                </h3>
                <p class="muted">
                  {item.kind === 'correction' ? 'Correction update' : 'New assisted application'} · Attempts:
                  {item.attempts}
                </p>
              </div>
              <Badge label={badge.label} tone={badge.tone} />
            </div>

            {#if item.lastError}
              <Notice tone="danger" role="alert" title="Sync note">
                <p>{item.lastError}</p>
              </Notice>
            {/if}

            {#if item.status === 'conflict' && item.serverSnapshot}
              <div class="conflict-diff" aria-label="Conflict differences">
                <p>
                  <strong>Version conflict (server is now at v{item.serverSnapshot.version}):</strong>
                  Compare your queued changes with the latest council record before choosing what to do.
                </p>
                {#if diffRows.length === 0}
                  <p class="muted">No field differences detected; server version changed on another field.</p>
                {:else}
                  {#each diffRows as row (row.field)}
                    <div class="conflict-row">
                      <strong>{row.label}</strong>
                      <div>
                        <span>Your queued copy</span>
                        <p>{row.localValue}</p>
                      </div>
                      <div>
                        <span>Latest council record</span>
                        <p>{row.serverValue}</p>
                      </div>
                    </div>
                  {/each}
                {/if}
              </div>
            {/if}

            <div class="action-row">
              {#if item.status === 'conflict' && item.serverSnapshot}
                <button
                  type="button"
                  class="btn btn-primary"
                  onclick={() => void handleResolveConflict(item.id)}
                >
                  Resubmit over latest version
                </button>
                <button
                  type="button"
                  class="btn btn-secondary"
                  onclick={() => void offlineQueue.discardItem(item.id)}
                >
                  Discard local copy
                </button>
              {:else if item.status === 'waiting' || item.status === 'failed'}
                <button
                  type="button"
                  class="btn btn-secondary"
                  onclick={() => void handleRetry(item.id)}
                >
                  Retry now
                </button>
                <button
                  type="button"
                  class="btn btn-secondary"
                  onclick={() => void offlineQueue.discardItem(item.id)}
                >
                  Discard
                </button>
              {:else if item.status === 'delivered' && item.deliveredRecordId}
                <a
                  class="btn btn-secondary"
                  href={`/coordinator/records/${item.deliveredRecordId}`}
                  onclick={(e) =>
                    item.deliveredRecordId &&
                    onNavigate(`/coordinator/records/${item.deliveredRecordId}`, e)}
                >
                  Open delivered record
                </a>
              {/if}
            </div>
          </article>
        {/each}
      </div>
    {/if}
  </section>

  <section class="public-card" aria-labelledby="assigned-records-heading">
    <h2 id="assigned-records-heading">Assigned site records</h2>
    <p class="muted">
      Search existing records at your site first to avoid duplicate registrations.
    </p>

    <form class="coordinator-search" onsubmit={handleSearch}>
      <label class="field-inline" for="coord-search">
        <span>Search name, reference, or practice</span>
        <input
          id="coord-search"
          type="search"
          bind:value={searchQuery}
          placeholder="e.g., Mika or CCZ-0001"
        />
      </label>

      <label class="field-inline" for="coord-status">
        <span>Status</span>
        <select id="coord-status" bind:value={statusFilter}>
          <option value="">All statuses</option>
          <option value="received">Received</option>
          <option value="under_review">Under review</option>
          <option value="changes_requested">Changes requested</option>
          <option value="verified">Verified</option>
          <option value="declined">Declined</option>
        </select>
      </label>

      <button type="submit" class="btn btn-primary" disabled={loading}>
        {loading ? 'Searching…' : 'Filter'}
      </button>
    </form>

    {#if errorMessage}
      <Notice tone="warning" title="Could not load server records">
        <p>{errorMessage}</p>
      </Notice>
    {/if}

    {#if loading}
      <LoadingSkeleton lines={3} label="Loading assigned records…" />
    {:else}
      <p class="muted" role="status" aria-live="polite">
        Showing {recordEntries.length} {recordEntries.length === 1 ? 'assigned record' : 'assigned records'}.
      </p>
    {/if}

    {#if !loading && recordEntries.length === 0}
      <EmptyState
        title="No assigned records found for this site."
        body="Try clearing your search or status filter, or start a new assisted intake."
      />
    {:else if recordEntries.length > 0}
      <ul class="coordinator-record-list">
        {#each recordEntries as { rec, badge } (rec.id)}
          <li>
            <a
              href={`/coordinator/records/${rec.id}`}
              onclick={(e) => onNavigate(`/coordinator/records/${rec.id}`, e)}
            >
              {rec.displayName}
              <small>
                {rec.councilReference ?? 'No ref'} · {rec.domain} · {rec.practice}
              </small>
            </a>
            <Badge label={badge.label} tone={badge.tone} />
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <NotificationList {onNavigate} />
</section>

<style>
  .queue-item {
    display: grid;
    gap: var(--space-3);
  }

  .queue-title h3,
  .queue-title p {
    margin: 0;
  }

  .conflict-diff {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--tone-danger-bg);
    border: 1px solid var(--color-border-soft);
  }

  .conflict-diff > p {
    margin: 0;
  }

  .conflict-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-2);
    padding: var(--space-3);
    border-radius: var(--radius);
    background: var(--color-surface);
    border: 1px solid var(--color-divider);
  }

  .conflict-row > strong {
    font-size: var(--text-sm);
    color: var(--color-ink);
  }

  .conflict-row > div {
    min-width: 0;
    display: grid;
    gap: var(--space-1);
  }

  .conflict-row > div > span {
    font-size: var(--text-eyebrow);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--color-ink-muted);
  }

  .conflict-row > div > p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  @media (min-width: 640px) {
    .conflict-row {
      grid-template-columns: 9rem minmax(0, 1fr) minmax(0, 1fr);
      align-items: start;
      gap: var(--space-3);
    }
  }
</style>
