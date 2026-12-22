<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type NotificationsResponse } from '../lib/api';
  import { normalizePath, type RoutePath } from '../lib/router.svelte';
  import Badge, { type BadgeTone } from './Badge.svelte';
  import EmptyState from './EmptyState.svelte';
  import LoadingSkeleton from './LoadingSkeleton.svelte';
  import Notice from './Notice.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  let data = $state<NotificationsResponse | null>(null);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);

  function notificationCategory(summary: string): { label: string; tone: BadgeTone } {
    const lower = summary.toLowerCase();
    if (lower.includes('declined') || lower.includes('cancelled')) {
      return { label: 'Attention', tone: 'danger' };
    }
    if (lower.includes('offer') || lower.includes('changes') || lower.includes('review')) {
      return { label: 'Action', tone: 'warning' };
    }
    if (lower.includes('verified') || lower.includes('confirmed') || lower.includes('completed')) {
      return { label: 'Update', tone: 'success' };
    }
    return { label: 'Notice', tone: 'info' };
  }

  const entries = $derived(
    (data?.items ?? []).map((item) => ({
      item,
      targetPath: normalizePath(item.linkPath),
      category: notificationCategory(item.summary),
    })),
  );

  function formatTimestamp(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso;
    return parsed.toLocaleString('en-PH', {
      dateStyle: 'medium',
      timeStyle: 'short',
    });
  }

  async function loadNotifications() {
    loading = true;
    errorMessage = null;
    try {
      data = await api.notifications();
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load in-app notifications right now.';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadNotifications();
  });
</script>

<section class="public-card notif-panel" aria-labelledby="in-app-notifications-heading">
  <div class="notif-head">
    <div>
      <h2 id="in-app-notifications-heading">In-app notifications</h2>
      <p class="muted">{data?.disclaimer ?? 'In-app example — no SMS or email is sent.'}</p>
    </div>
    <button
      type="button"
      class="btn btn-secondary"
      disabled={loading}
      onclick={() => void loadNotifications()}
    >
      {loading ? 'Refreshing…' : 'Refresh'}
    </button>
  </div>

  {#if errorMessage}
    <Notice tone="warning" title="Could not load notifications">
      <p>{errorMessage}</p>
    </Notice>
  {:else if loading && !data}
    <LoadingSkeleton lines={3} label="Loading notifications…" />
  {:else if entries.length === 0}
    <EmptyState
      title="No notifications yet."
      body="Activity updates for your applications, referrals, and reviews will appear here."
    />
  {:else}
    <ul class="notification-list notif-rows">
      {#each entries as { item, targetPath, category } (item.id)}
        <li class="notif-row">
          <div class="notif-row-main">
            <Badge label={category.label} tone={category.tone} />
            <a class="notif-link" href={targetPath} onclick={(e) => onNavigate(targetPath, e)}>
              {item.summary}
            </a>
          </div>
          <time class="notif-time" datetime={item.createdAt}>{formatTimestamp(item.createdAt)}</time>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .notif-panel {
    display: grid;
    gap: var(--space-3);
  }

  .notif-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .notif-head h2 {
    margin: 0 0 var(--space-1);
  }

  .notif-head p {
    margin: 0;
  }

  .notif-rows {
    margin: 0;
  }

  .notif-row {
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-2);
    border-radius: var(--radius);
  }

  .notif-row-main {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    min-width: 0;
    flex: 1 1 14rem;
  }

  .notif-link {
    display: inline-flex;
    align-items: center;
    min-height: var(--tap-min);
    color: var(--color-link);
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .notif-time {
    font-size: var(--text-sm);
    color: var(--color-ink-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
