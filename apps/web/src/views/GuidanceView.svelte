<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type GuidanceResponse } from '../lib/api';
  import { normalizePath, type RoutePath } from '../lib/router.svelte';
  import Badge from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  let guidance = $state<GuidanceResponse | null>(null);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);
  let selectedTopic = $state<string>('all');

  const topicLabels = $derived(
    new Map((guidance?.topics ?? []).map((entry) => [entry.id, entry.label])),
  );

  const selectedTopicLabel = $derived(
    selectedTopic === 'all' ? 'all topics' : (topicLabels.get(selectedTopic) ?? selectedTopic),
  );

  const filteredItems = $derived(
    (!guidance
      ? []
      : selectedTopic === 'all'
        ? guidance.items
        : guidance.items.filter((item) => item.topic === selectedTopic)
    ).map((item) => ({
      item,
      topicLabel: topicLabels.get(item.topic) ?? item.topic,
      targetPath: item.nextStepPath ? normalizePath(item.nextStepPath) : null,
    })),
  );

  async function loadGuidance() {
    loading = true;
    errorMessage = null;
    try {
      guidance = await api.guidance();
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load support & guidance content right now.';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void loadGuidance();
  });
</script>

<section class="public-stack" aria-labelledby="guidance-heading">
  <header class="page-header">
    <p class="view-id">P06</p>
    <h1 id="guidance-heading">Support &amp; guidance</h1>
    <p class="lead">
      Plain-language notes on formalization, intellectual property, and assisted registration routes.
    </p>
  </header>

  <Notice tone="info" title="Important notice (pending council confirmation)">
    <p>
      {guidance?.disclaimer ??
        'These guidance notes are prepared examples for general information only — not legal advice, not a business permit, and not government certification.'}
    </p>
  </Notice>

  {#if errorMessage}
    <Notice tone="danger" role="alert" title="Could not load guidance">
      <p>{errorMessage}</p>
    </Notice>
  {/if}

  {#if guidance && guidance.topics.length > 0}
    <div class="action-row" role="group" aria-label="Filter guidance by topic">
      <button
        type="button"
        class="btn btn-secondary"
        aria-pressed={selectedTopic === 'all'}
        onclick={() => (selectedTopic = 'all')}
      >
        All topics
      </button>
      {#each guidance.topics as topic (topic.id)}
        <button
          type="button"
          class="btn btn-secondary"
          aria-pressed={selectedTopic === topic.id}
          onclick={() => (selectedTopic = topic.id)}
        >
          {topic.label}
        </button>
      {/each}
    </div>
  {/if}

  <p class="muted" role="status" aria-live="polite">
    {#if loading}
      Loading guidance cards…
    {:else}
      Showing {filteredItems.length} {filteredItems.length === 1 ? 'guidance note' : 'guidance notes'}
      {selectedTopic === 'all' ? 'across all topics' : `for ${selectedTopicLabel}`}.
    {/if}
  </p>

  {#if loading}
    <LoadingSkeleton lines={4} label="Loading guidance cards…" />
  {:else if filteredItems.length === 0 && !errorMessage}
    <EmptyState
      title="No guidance notes match this topic"
      body="Select another topic or show all guidance notes."
      actionLabel="Show all topics"
      onAction={() => (selectedTopic = 'all')}
    />
  {:else if filteredItems.length > 0}
    <ul class="card-list">
      {#each filteredItems as entry (entry.item.id)}
        <li class="public-card guidance-card">
          <div class="guidance-head">
            <Badge label={entry.topicLabel} tone="info" />
            <span class="muted">Last reviewed: {entry.item.lastReviewed}</span>
          </div>

          <h2>{entry.item.title}</h2>
          <p>{entry.item.summary}</p>

          {#if entry.item.points.length > 0}
            <ul class="guidance-points">
              {#each entry.item.points as point (point)}
                <li>{point}</li>
              {/each}
            </ul>
          {/if}

          <p class="muted">Source: {entry.item.sourceLabel}</p>

          {#if entry.item.nextStepLabel && entry.targetPath}
            <div class="action-row">
              <a
                class="btn btn-secondary"
                href={entry.targetPath}
                onclick={(e) => entry.targetPath && onNavigate(entry.targetPath, e)}
              >
                {entry.item.nextStepLabel}
              </a>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .guidance-card {
    display: grid;
    gap: var(--space-3);
  }

  .guidance-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .guidance-points {
    margin: 0;
    padding-left: 1.25rem;
    display: grid;
    gap: var(--space-1);
  }
</style>
