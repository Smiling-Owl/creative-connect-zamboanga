<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type PublicOpportunity } from '../lib/api';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge, { type BadgeTone } from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  type StatusFilter = 'all' | 'published' | 'closed' | 'cancelled';

  let opportunities = $state<PublicOpportunity[]>([]);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);
  let statusFilter = $state<StatusFilter>('all');

  const filters: { id: StatusFilter; label: string }[] = [
    { id: 'all', label: 'All statuses' },
    { id: 'published', label: 'Open (published)' },
    { id: 'closed', label: 'Closed' },
    { id: 'cancelled', label: 'Cancelled' },
  ];

  const filtered = $derived(
    (statusFilter === 'all'
      ? opportunities
      : opportunities.filter((opp) => opp.state === statusFilter)
    ).map((opp) => ({
      opp,
      badge: statusMeta(opp.state),
    })),
  );

  function statusMeta(state: string): { label: string; tone: BadgeTone } {
    switch (state) {
      case 'published':
        return { label: 'Open (published)', tone: 'success' };
      case 'closed':
        return { label: 'Closed', tone: 'neutral' };
      case 'cancelled':
        return { label: 'Cancelled', tone: 'danger' };
      default:
        return { label: 'Draft', tone: 'neutral' };
    }
  }

  async function loadOpportunities() {
    loading = true;
    errorMessage = null;
    try {
      opportunities = await api.opportunities();
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load opportunities from the API right now.';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadOpportunities();
  });
</script>

<section class="public-stack" aria-labelledby="opportunities-heading">
  <header class="page-header">
    <p class="view-id">P04</p>
    <h1 id="opportunities-heading">Opportunities</h1>
    <p class="lead">
      Published council opportunities with clear eligibility, deadlines, and capacity. Closed and cancelled offers
      remain marked so applicants know their status.
    </p>
  </header>

  <div class="action-row" role="group" aria-label="Filter opportunities by status">
    {#each filters as item (item.id)}
      <button
        type="button"
        class="btn btn-secondary"
        aria-pressed={statusFilter === item.id}
        onclick={() => (statusFilter = item.id)}
      >
        {item.label}
      </button>
    {/each}
  </div>

  {#if errorMessage}
    <Notice tone="danger" role="alert" title="Could not load opportunities">
      <p>{errorMessage}</p>
    </Notice>
  {/if}

  <p class="muted" role="status" aria-live="polite">
    {#if loading}
      Loading opportunities…
    {:else}
      Showing {filtered.length} {filtered.length === 1 ? 'opportunity' : 'opportunities'}.
    {/if}
  </p>

  {#if loading}
    <LoadingSkeleton lines={4} label="Loading opportunities…" />
  {:else if filtered.length === 0}
    <EmptyState
      title="No opportunities found"
      body={statusFilter === 'all'
        ? 'No published opportunities are available in PostgreSQL yet.'
        : 'No opportunities match the selected status filter.'}
      actionLabel={statusFilter !== 'all' ? 'Show all statuses' : undefined}
      onAction={statusFilter !== 'all' ? () => (statusFilter = 'all') : undefined}
    />
  {:else if filtered.length > 0}
    <ul class="card-list">
      {#each filtered as { opp, badge } (opp.id)}
        <li class="public-card opp-card">
          <div class="opp-card-head">
            <div>
              <h2>
                <a href={`/opportunities/${opp.id}`} onclick={(e) => onNavigate(`/opportunities/${opp.id}`, e)}>
                  {opp.title}
                </a>
              </h2>
              <p class="muted">{opp.providerName} · {opp.kind} · {opp.cost}</p>
            </div>
            <Badge label={badge.label} tone={badge.tone} />
          </div>

          <p>{opp.description}</p>
          <p class="muted">
            Eligibility: {opp.eligibility}
          </p>
          <p class="muted">
            Deadline: {opp.deadlineDate} · Capacity: {opp.capacity} · Mode: {opp.deliveryLocation}
          </p>

          <div class="action-row">
            <a
              class="btn btn-secondary"
              href={`/opportunities/${opp.id}`}
              onclick={(e) => onNavigate(`/opportunities/${opp.id}`, e)}
            >
              View opportunity details
            </a>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .opp-card {
    display: grid;
    gap: var(--space-3);
  }

  .opp-card-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .opp-card-head h2 {
    margin-bottom: var(--space-1);
  }

  .opp-card-head p {
    margin: 0;
  }
</style>
