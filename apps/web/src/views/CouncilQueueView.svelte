<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type AppState, type CouncilQueueItem } from '../lib/api';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge, { type BadgeTone } from '../components/Badge.svelte';
  import CouncilJobsPanel from '../components/CouncilJobsPanel.svelte';
  import CouncilOverviewPanel from '../components/CouncilOverviewPanel.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';
  import NotificationList from '../components/NotificationList.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  type QueueFilter =
    | 'all'
    | 'pending'
    | 'updates'
    | 'cases'
    | 'duplicates'
    | 'overdue'
    | 'verified'
    | 'declined';

  const filters: { id: QueueFilter; label: string }[] = [
    { id: 'all', label: 'All' },
    { id: 'pending', label: 'Pending review' },
    { id: 'updates', label: 'Pending updates' },
    { id: 'cases', label: 'Open cases' },
    { id: 'duplicates', label: 'Duplicates' },
    { id: 'overdue', label: 'Overdue' },
    { id: 'verified', label: 'Verified' },
    { id: 'declined', label: 'Declined' },
  ];

  let activeFilter = $state<QueueFilter>('all');
  let searchQuery = $state('');
  let items = $state<CouncilQueueItem[]>([]);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);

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
        return { label: 'Declined — see reason', tone: 'danger' };
    }
  }

  const queueEntries = $derived(
    items.map((item) => ({
      item,
      badge: appStateBadge(item.record.appState),
    })),
  );

  async function loadQueue() {
    loading = true;
    errorMessage = null;
    try {
      items = await api.councilQueue({
        filter: activeFilter,
        q: searchQuery.trim() || undefined,
      });
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load the council review queue right now.';
    } finally {
      loading = false;
    }
  }

  function selectFilter(next: QueueFilter) {
    activeFilter = next;
    void loadQueue();
  }

  function handleSearch(event: SubmitEvent) {
    event.preventDefault();
    void loadQueue();
  }

  onMount(() => {
    void loadQueue();
  });
</script>

<section class="public-stack" aria-labelledby="council-queue-heading">
  <header class="page-header">
    <p class="view-id">M01</p>
    <h1 id="council-queue-heading">Council overview &amp; review queue</h1>
    <p class="lead">
      Review creative applications, resolve possible duplicates, approve public-content updates, and handle open cases.
    </p>
  </header>

  <CouncilOverviewPanel />

  <div class="queue-filter-bar" role="group" aria-label="Filter review queue">
    {#each filters as f (f.id)}
      <button
        type="button"
        class={['filter-pill', activeFilter === f.id && 'is-active']}
        aria-pressed={activeFilter === f.id}
        onclick={() => selectFilter(f.id)}
      >
        {f.label}
      </button>
    {/each}
  </div>

  <form class="public-card filter-grid" onsubmit={handleSearch}>
    <label class="field-inline" for="council-search">
      <span>Search by reference, display name, or practice</span>
      <input
        id="council-search"
        type="search"
        bind:value={searchQuery}
        placeholder="e.g., CCZ-0001 or weaving"
      />
    </label>
    <button type="submit" class="btn btn-primary" disabled={loading}>
      {loading ? 'Searching…' : 'Search'}
    </button>
  </form>

  {#if errorMessage}
    <Notice tone="danger" role="alert" title="Could not load review queue">
      <p>{errorMessage}</p>
    </Notice>
  {/if}

  {#if loading}
    <div class="public-card">
      <LoadingSkeleton lines={4} label="Loading council queue…" />
    </div>
  {:else}
    <p class="muted" role="status" aria-live="polite">
      Showing {queueEntries.length} {queueEntries.length === 1 ? 'record' : 'records'} in queue.
    </p>
  {/if}

  {#if !loading && queueEntries.length === 0}
    <EmptyState
      title="No records match this filter"
      body="Try another queue filter or clear the search query."
      actionLabel={activeFilter !== 'all' || searchQuery ? 'Show all records' : undefined}
      onAction={activeFilter !== 'all' || searchQuery
        ? () => {
            searchQuery = '';
            selectFilter('all');
          }
        : undefined}
    />
  {:else if queueEntries.length > 0}
    <ul class="card-list">
      {#each queueEntries as { item, badge } (item.record.id)}
        <li class="public-card queue-card">
          <div class="queue-card-head">
            <div>
              <h2>
                <a
                  href={`/council/applications/${item.record.id}`}
                  onclick={(e) => onNavigate(`/council/applications/${item.record.id}`, e)}
                >
                  {item.record.councilReference ?? 'No ref'} · {item.record.displayName}
                </a>
              </h2>
              <p class="muted">
                {item.record.domain} · {item.record.subsector} · {item.record.generalLocation}
              </p>
            </div>
            <div class="badge-group">
              <Badge label={badge.label} tone={badge.tone} />
              {#if item.record.isOverdue}
                <Badge label="Overdue (5+ days)" tone="danger" />
              {/if}
              {#if item.record.duplicateFlag}
                <Badge label="Possible duplicate — council must resolve" tone="warning" />
              {/if}
              {#if item.record.updatePending}
                <Badge label="Update waiting for council review" tone="warning" />
              {/if}
              {#if item.openCaseCount > 0}
                <Badge
                  label={`${item.openCaseCount} open ${item.openCaseCount === 1 ? 'case' : 'cases'}`}
                  tone="warning"
                />
              {/if}
            </div>
          </div>

          <p>{item.record.practice}</p>

          <div class="action-row">
            <a
              class="btn btn-secondary"
              href={`/council/applications/${item.record.id}`}
              onclick={(e) => onNavigate(`/council/applications/${item.record.id}`, e)}
            >
              Open review
            </a>
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  <CouncilJobsPanel />

  <NotificationList {onNavigate} />
</section>

<style>
  .queue-filter-bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding: var(--space-2);
    border-radius: var(--radius-lg);
    background: var(--color-track);
  }

  .filter-pill {
    min-height: var(--tap-min);
    padding: 0 var(--space-3);
    border: 1px solid transparent;
    border-radius: 999px;
    background: transparent;
    color: var(--color-ink-muted);
    font: inherit;
    font-size: var(--text-sm);
    font-weight: 600;
    cursor: pointer;
  }

  .filter-pill:hover {
    color: var(--color-ink);
    background: var(--color-surface-muted);
  }

  .filter-pill.is-active {
    background: var(--color-surface);
    color: var(--color-ink);
    font-weight: 700;
    border-color: var(--color-border-soft);
    box-shadow: var(--shadow-card);
  }

  .queue-card {
    display: grid;
    gap: var(--space-3);
  }

  .queue-card-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .queue-card-head h2 {
    margin-bottom: var(--space-1);
  }

  .queue-card-head p {
    margin: 0;
  }

  .badge-group {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
