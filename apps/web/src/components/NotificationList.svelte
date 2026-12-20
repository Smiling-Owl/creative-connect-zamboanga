<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type NotificationsResponse } from '../lib/api';
  import { normalizePath, type RoutePath } from '../lib/router.svelte';
  import Notice from './Notice.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  let data = $state<NotificationsResponse | null>(null);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);

  const entries = $derived(
    (data?.items ?? []).map((item) => ({
      item,
      targetPath: normalizePath(item.linkPath),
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

<section class="public-card" aria-labelledby="in-app-notifications-heading">
  <div class="notif-head">
    <div>
      <h2 id="in-app-notifications-heading">In-app notifications</h2>
      <p class="muted">{data?.disclaimer ?? 'In-app example — no SMS or email is sent.'}</p>
    </div>
    <button type="button" class="btn btn-secondary" disabled={loading} onclick={() => void loadNotifications()}>
      {loading ? 'Refreshing…' : 'Refresh'}
    </button>
  </div>

  {#if errorMessage}
    <Notice tone="warning" title="Could not load notifications">
      <p>{errorMessage}</p>
    </Notice>
  {:else if loading && !data}
    <p class="muted" role="status" aria-live="polite">Loading notifications…</p>
  {:else if entries.length === 0}
    <p class="muted">No notifications yet.</p>
  {:else}
    <ul class="notification-list">
      {#each entries as { item, targetPath } (item.id)}
        <li>
          <a href={targetPath} onclick={(e) => onNavigate(targetPath, e)}>
            {item.summary}
          </a>
          <time datetime={item.createdAt}>{formatTimestamp(item.createdAt)}</time>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .notif-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }
</style>
