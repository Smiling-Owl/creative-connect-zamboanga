<script lang="ts">
  import { onMount } from 'svelte';
  import {
    api,
    ApiClientError,
    type CouncilGuidanceItem,
    type GuidanceTopicId,
  } from '../lib/api';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  let items = $state<CouncilGuidanceItem[]>([]);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let actionBusy = $state(false);
  let actionError = $state<string | null>(null);
  let actionSuccess = $state<string | null>(null);

  // Editor form state (create or edit)
  let editingId = $state<string | null>(null);
  let topic = $state<GuidanceTopicId>('formalization');
  let title = $state('');
  let summary = $state('');
  let pointsText = $state('');
  let sourceLabel = $state('');
  let lastReviewed = $state('2026-12-22');
  let nextStepLabel = $state('');
  let nextStepPath = $state('');
  let sortOrder = $state(100);
  let isPublished = $state(true);
  let deletingId = $state<string | null>(null);

  function resetForm() {
    editingId = null;
    topic = 'formalization';
    title = '';
    summary = '';
    pointsText = '';
    sourceLabel = '';
    lastReviewed = '2026-12-22';
    nextStepLabel = '';
    nextStepPath = '';
    sortOrder = 100;
    isPublished = true;
  }

  function startEdit(item: CouncilGuidanceItem) {
    editingId = item.id;
    topic = item.topic;
    title = item.title;
    summary = item.summary;
    pointsText = item.points.join('\n');
    sourceLabel = item.sourceLabel;
    lastReviewed = item.lastReviewed;
    nextStepLabel = item.nextStepLabel ?? '';
    nextStepPath = item.nextStepPath ?? '';
    sortOrder = item.sortOrder;
    isPublished = item.isPublished;
    actionError = null;
    actionSuccess = null;
  }

  function parsePoints(raw: string): string[] {
    return raw
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean);
  }

  async function loadGuidance() {
    loading = true;
    loadError = null;
    try {
      items = await api.councilGuidance();
    } catch (err) {
      loadError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load guidance items right now.';
    } finally {
      loading = false;
    }
  }

  async function handleSave(event: SubmitEvent) {
    event.preventDefault();
    actionError = null;
    actionSuccess = null;

    const points = parsePoints(pointsText);
    if (!title.trim() || !summary.trim() || !sourceLabel.trim() || !lastReviewed.trim() || points.length === 0) {
      actionError =
        'Complete title, summary, source label, last reviewed date, and at least one bullet point.';
      return;
    }
    const cleanPath = nextStepPath.trim();
    if (cleanPath && (!cleanPath.startsWith('/') || cleanPath.startsWith('//'))) {
      actionError = 'Next step path must be an internal route starting with / (for example, /apply).';
      return;
    }

    actionBusy = true;
    try {
      const payload = {
        topic,
        title: title.trim(),
        summary: summary.trim(),
        points,
        sourceLabel: sourceLabel.trim(),
        lastReviewed: lastReviewed.trim(),
        nextStepLabel: nextStepLabel.trim() ? nextStepLabel.trim() : null,
        nextStepPath: cleanPath ? cleanPath : null,
        sortOrder: Number.isFinite(sortOrder) ? Math.trunc(sortOrder) : 100,
        isPublished,
      };
      if (editingId) {
        await api.updateGuidance(editingId, payload);
        actionSuccess = `Updated guidance card "${payload.title}".`;
      } else {
        await api.createGuidance(payload);
        actionSuccess = `Created guidance card "${payload.title}".`;
      }
      resetForm();
      await loadGuidance();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to save guidance card.';
    } finally {
      actionBusy = false;
    }
  }

  async function handleTogglePublish(item: CouncilGuidanceItem) {
    actionBusy = true;
    actionError = null;
    actionSuccess = null;
    try {
      await api.updateGuidance(item.id, {
        topic: item.topic,
        title: item.title,
        summary: item.summary,
        points: item.points,
        sourceLabel: item.sourceLabel,
        lastReviewed: item.lastReviewed,
        nextStepLabel: item.nextStepLabel,
        nextStepPath: item.nextStepPath,
        sortOrder: item.sortOrder,
        isPublished: !item.isPublished,
      });
      actionSuccess = !item.isPublished
        ? `Published "${item.title}" to public guidance.`
        : `Unpublished "${item.title}" (moved to draft).`;
      await loadGuidance();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to update publish state.';
    } finally {
      actionBusy = false;
    }
  }

  async function handleDelete(item: CouncilGuidanceItem) {
    actionBusy = true;
    actionError = null;
    actionSuccess = null;
    try {
      await api.deleteGuidance(item.id);
      deletingId = null;
      if (editingId === item.id) {
        resetForm();
      }
      actionSuccess = `Deleted guidance card "${item.title}".`;
      await loadGuidance();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to delete guidance card.';
    } finally {
      actionBusy = false;
    }
  }

  onMount(() => {
    void loadGuidance();
  });
</script>

<section class="public-stack" aria-labelledby="cms-heading">
  <header class="page-header">
    <p class="view-id">M07</p>
    <h1 id="cms-heading">Support &amp; guidance CMS</h1>
    <p class="lead">
      Create, edit, publish, unpublish, or remove the guidance cards shown on the public Support &amp; guidance page.
    </p>
  </header>

  <div class="action-row">
    <a class="btn btn-secondary" href="/council" onclick={(e) => onNavigate('/council', e)}>
      Back to review queue
    </a>
    <a class="btn btn-secondary" href="/guidance" onclick={(e) => onNavigate('/guidance', e)}>
      View public guidance
    </a>
  </div>

  {#if actionSuccess}
    <Notice tone="success" title={actionSuccess} />
  {/if}
  {#if actionError}
    <Notice tone="danger" role="alert" title="Action failed">
      <p>{actionError}</p>
    </Notice>
  {/if}
  {#if loadError}
    <Notice tone="danger" role="alert" title="Could not load guidance items">
      <p>{loadError}</p>
    </Notice>
  {/if}

  <form class="public-card cms-form" novalidate onsubmit={handleSave}>
    <h2>{editingId ? 'Edit guidance card' : 'Create guidance card'}</h2>

    <div class="filter-grid">
      <label class="field-inline" for="cms-topic">
        <span>Topic</span>
        <select id="cms-topic" bind:value={topic}>
          <option value="formalization">Registration and permits</option>
          <option value="ip">Work and rights</option>
          <option value="support">Support and referrals</option>
        </select>
      </label>

      <label class="field-inline" for="cms-title">
        <span>Title</span>
        <input id="cms-title" type="text" required bind:value={title} />
      </label>

      <label class="field-inline" for="cms-sort">
        <span>Sort order</span>
        <input id="cms-sort" type="number" step="1" bind:value={sortOrder} />
      </label>
    </div>

    <label class="field-inline" for="cms-summary">
      <span>Summary</span>
      <textarea id="cms-summary" required bind:value={summary}></textarea>
    </label>

    <label class="field-inline" for="cms-points">
      <span>Bullet points (one per line)</span>
      <textarea
        id="cms-points"
        required
        placeholder="Enter each guidance point on its own line."
        bind:value={pointsText}
      ></textarea>
    </label>

    <div class="filter-grid">
      <label class="field-inline" for="cms-source">
        <span>Source label</span>
        <input
          id="cms-source"
          type="text"
          required
          placeholder="e.g., Council placeholder note (pending confirmation)"
          bind:value={sourceLabel}
        />
      </label>

      <label class="field-inline" for="cms-reviewed">
        <span>Last reviewed</span>
        <input id="cms-reviewed" type="text" required bind:value={lastReviewed} />
      </label>
    </div>

    <div class="filter-grid">
      <label class="field-inline" for="cms-next-label">
        <span>Next step button label (optional)</span>
        <input id="cms-next-label" type="text" bind:value={nextStepLabel} />
      </label>

      <label class="field-inline" for="cms-next-path">
        <span>Next step internal path (optional)</span>
        <input
          id="cms-next-path"
          type="text"
          placeholder="e.g., /apply or /directory"
          bind:value={nextStepPath}
        />
      </label>
    </div>

    <label class="check-field" for="cms-published">
      <input id="cms-published" type="checkbox" bind:checked={isPublished} />
      <span>Published (visible on the public Support &amp; guidance page)</span>
    </label>

    <div class="action-row">
      <button type="submit" class="btn btn-primary" disabled={actionBusy}>
        {actionBusy ? 'Saving…' : editingId ? 'Save card changes' : 'Create guidance card'}
      </button>
      {#if editingId}
        <button type="button" class="btn btn-secondary" onclick={resetForm}>
          Cancel edit
        </button>
      {/if}
    </div>
  </form>

  <section class="public-card cms-list" aria-labelledby="cms-list-heading">
    <h2 id="cms-list-heading">All guidance cards ({items.length})</h2>
    {#if loading}
      <LoadingSkeleton lines={4} label="Loading guidance cards…" />
    {:else if items.length === 0}
      <EmptyState
        title="No guidance cards in the database yet."
        body="Use the form above to create and publish support guidance notes."
      />
    {:else}
      <ul class="record-list">
        {#each items as item (item.id)}
          <li class="cms-row">
            <div class="cms-row-head">
              <div>
                <strong>{item.title}</strong>
                <p class="muted">
                  Topic: {item.topic} · Sort: {item.sortOrder} · Reviewed: {item.lastReviewed}
                </p>
              </div>
              <div class="badge-row">
                <Badge
                  label={item.isPublished ? 'Published' : 'Draft'}
                  tone={item.isPublished ? 'success' : 'neutral'}
                />
              </div>
            </div>

            <p>{item.summary}</p>

            <div class="action-row">
              <button type="button" class="btn btn-secondary" onclick={() => startEdit(item)}>
                Edit
              </button>
              <button
                type="button"
                class="btn btn-secondary"
                disabled={actionBusy}
                onclick={() => void handleTogglePublish(item)}
              >
                {item.isPublished ? 'Unpublish' : 'Publish'}
              </button>
              {#if deletingId === item.id}
                <button
                  type="button"
                  class="btn btn-danger"
                  disabled={actionBusy}
                  onclick={() => void handleDelete(item)}
                >
                  Confirm delete
                </button>
                <button
                  type="button"
                  class="btn btn-secondary"
                  onclick={() => (deletingId = null)}
                >
                  Cancel
                </button>
              {:else}
                <button
                  type="button"
                  class="btn btn-secondary"
                  onclick={() => (deletingId = item.id)}
                >
                  Delete
                </button>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
</section>

<style>
  .cms-form,
  .cms-list,
  .cms-row {
    display: grid;
    gap: var(--space-3);
  }

  .cms-row-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .badge-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
