<script lang="ts">
  import { onMount } from 'svelte';
  import {
    api,
    ApiClientError,
    type CouncilOpportunityDto,
    type OpportunityState,
  } from '../lib/api';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge, { type BadgeTone } from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  let opportunities = $state<CouncilOpportunityDto[]>([]);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);
  let actionBusyId = $state<string | null>(null);
  let actionError = $state<string | null>(null);
  let actionSuccess = $state<string | null>(null);
  let cancelReasons = $state<Record<string, string>>({});
  let cancellingId = $state<string | null>(null);

  function statusBadge(state: OpportunityState): { label: string; tone: BadgeTone } {
    switch (state) {
      case 'draft':
        return { label: 'Draft', tone: 'neutral' };
      case 'published':
        return { label: 'Open (published)', tone: 'success' };
      case 'closed':
        return { label: 'Closed', tone: 'neutral' };
      case 'cancelled':
        return { label: 'Cancelled', tone: 'danger' };
    }
  }

  const oppEntries = $derived(
    opportunities.map((opp) => ({
      opp,
      badge: statusBadge(opp.state),
    })),
  );

  async function loadOpportunities() {
    loading = true;
    errorMessage = null;
    try {
      opportunities = await api.councilOpportunities();
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load council opportunities right now.';
    } finally {
      loading = false;
    }
  }

  async function handlePublish(opp: CouncilOpportunityDto) {
    actionBusyId = opp.id;
    actionError = null;
    actionSuccess = null;
    try {
      await api.publishOpportunity(opp.id);
      actionSuccess = `Published "${opp.title}".`;
      await loadOpportunities();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to publish this opportunity.';
    } finally {
      actionBusyId = null;
    }
  }

  async function handleClose(opp: CouncilOpportunityDto) {
    actionBusyId = opp.id;
    actionError = null;
    actionSuccess = null;
    try {
      await api.closeOpportunity(opp.id);
      actionSuccess = `Closed "${opp.title}".`;
      await loadOpportunities();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to close this opportunity.';
    } finally {
      actionBusyId = null;
    }
  }

  async function handleCancel(event: SubmitEvent, opp: CouncilOpportunityDto) {
    event.preventDefault();
    const reason = (cancelReasons[opp.id] ?? '').trim();
    if (!reason) {
      actionError = 'Enter a cancellation reason before cancelling this opportunity.';
      return;
    }
    actionBusyId = opp.id;
    actionError = null;
    actionSuccess = null;
    try {
      await api.cancelOpportunity(opp.id, reason);
      cancellingId = null;
      cancelReasons = { ...cancelReasons, [opp.id]: '' };
      actionSuccess = `Cancelled "${opp.title}" and updated all active referrals.`;
      await loadOpportunities();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to cancel this opportunity.';
    } finally {
      actionBusyId = null;
    }
  }

  onMount(() => {
    void loadOpportunities();
  });
</script>

<section class="public-stack" aria-labelledby="m03-heading">
  <header class="page-header">
    <p class="view-id">M03</p>
    <h1 id="m03-heading">Opportunity management</h1>
    <p class="lead">
      Create, publish, edit, close, or cancel council opportunities and open each referral roster.
    </p>
  </header>

  <div class="action-row">
    <a
      class="btn btn-primary"
      href="/council/opportunities/new"
      onclick={(e) => onNavigate('/council/opportunities/new', e)}
    >
      Create opportunity
    </a>
    <a class="btn btn-secondary" href="/council" onclick={(e) => onNavigate('/council', e)}>
      Back to review queue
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
  {#if errorMessage}
    <Notice tone="danger" role="alert" title="Could not load opportunities">
      <p>{errorMessage}</p>
    </Notice>
  {/if}

  {#if loading}
    <div class="public-card">
      <LoadingSkeleton lines={4} label="Loading opportunities…" />
    </div>
  {:else}
    <p class="muted" role="status" aria-live="polite">
      Showing {oppEntries.length} {oppEntries.length === 1 ? 'opportunity' : 'opportunities'}.
    </p>
  {/if}

  {#if !loading && oppEntries.length === 0}
    <EmptyState
      title="No opportunities yet"
      body="Create your first draft opportunity to start accepting creative interest and referrals."
      actionLabel="Create opportunity"
      onAction={() => onNavigate('/council/opportunities/new')}
    />
  {:else if oppEntries.length > 0}
    <ul class="card-list">
      {#each oppEntries as { opp, badge } (opp.id)}
        <li class="public-card opp-row">
          <div class="opp-row-head">
            <div>
              <h2>{opp.title}</h2>
              <p class="muted">
                {opp.providerName} · {opp.kind} · Deadline: {opp.deadlineDate}
              </p>
            </div>
            <div class="badge-group">
              <Badge label={badge.label} tone={badge.tone} />
              <Badge label={`${opp.usedPlaces} / ${opp.capacity} places used`} tone="info" />
            </div>
          </div>

          <p>{opp.description}</p>
          {#if opp.cancelReason}
            <p class="muted">Cancellation reason: {opp.cancelReason}</p>
          {/if}

          <div class="action-row">
            <a
              class="btn btn-primary"
              href={`/council/referrals/${opp.id}`}
              onclick={(e) => onNavigate(`/council/referrals/${opp.id}`, e)}
            >
              Referral tracker
            </a>
            {#if opp.state !== 'cancelled'}
              <a
                class="btn btn-secondary"
                href={`/council/opportunities/${opp.id}/edit`}
                onclick={(e) => onNavigate(`/council/opportunities/${opp.id}/edit`, e)}
              >
                Edit
              </a>
            {/if}
            {#if opp.state === 'draft'}
              <button
                type="button"
                class="btn btn-secondary"
                disabled={actionBusyId === opp.id}
                onclick={() => void handlePublish(opp)}
              >
                Publish
              </button>
            {/if}
            {#if opp.state === 'published'}
              <button
                type="button"
                class="btn btn-secondary"
                disabled={actionBusyId === opp.id}
                onclick={() => void handleClose(opp)}
              >
                Close
              </button>
            {/if}
            {#if opp.state === 'draft' || opp.state === 'published'}
              <button
                type="button"
                class="btn btn-secondary"
                disabled={actionBusyId === opp.id}
                onclick={() => (cancellingId = cancellingId === opp.id ? null : opp.id)}
              >
                {cancellingId === opp.id ? 'Keep active' : 'Cancel opportunity'}
              </button>
            {/if}
          </div>

          {#if cancellingId === opp.id}
            <form class="cancel-form" novalidate onsubmit={(e) => void handleCancel(e, opp)}>
              <p class="muted">
                Cancelling cascades all active referrals for this opportunity to Cancelled and records the reason.
              </p>
              <label class="field-inline" for={`cancel-reason-${opp.id}`}>
                <span>Cancellation reason (required)</span>
                <textarea
                  id={`cancel-reason-${opp.id}`}
                  required
                  value={cancelReasons[opp.id] ?? ''}
                  oninput={(e) => {
                    cancelReasons = {
                      ...cancelReasons,
                      [opp.id]: (e.currentTarget as HTMLTextAreaElement).value,
                    };
                  }}
                ></textarea>
              </label>
              <div class="action-row">
                <button type="submit" class="btn btn-danger" disabled={actionBusyId === opp.id}>
                  Confirm cancellation
                </button>
              </div>
            </form>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .opp-row {
    display: grid;
    gap: var(--space-3);
  }

  .opp-row-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .opp-row-head h2 {
    margin-bottom: var(--space-1);
  }

  .opp-row-head p {
    margin: 0;
  }

  .badge-group {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .cancel-form {
    display: grid;
    gap: var(--space-3);
    padding-top: var(--space-3);
    border-top: 1px solid var(--color-divider);
  }
</style>
