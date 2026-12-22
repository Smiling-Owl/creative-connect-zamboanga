<script lang="ts">
  import { onMount } from 'svelte';
  import {
    api,
    ApiClientError,
    type AppState,
    type CreativeHomeResponse,
    type CreativeRecordDetail,
  } from '../lib/api';
  import { auth } from '../lib/auth.svelte';
  import { intakeDraft } from '../lib/intakeDraft.svelte';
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

  let home = $state<CreativeHomeResponse | null>(null);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);

  let reviewReason = $state('');
  let caseSubmitting = $state(false);
  let caseError = $state<string | null>(null);
  let caseSuccess = $state<string | null>(null);

  function appStatusMeta(state: AppState): { label: string; tone: BadgeTone; nextStep: string } {
    switch (state) {
      case 'received':
        return {
          label: 'Received by the council — reference shown',
          tone: 'info',
          nextStep: 'Your application is in the council queue. No action is needed while you wait.',
        };
      case 'under_review':
        return {
          label: 'Under council review',
          tone: 'info',
          nextStep: 'A council reviewer is checking your details and work samples.',
        };
      case 'changes_requested':
        return {
          label: 'Changes requested — see reason',
          tone: 'warning',
          nextStep: 'Review the council note below, update your application, and resubmit using the same reference.',
        };
      case 'verified':
        return {
          label: 'Verified member (council checks passed — not a quality rating)',
          tone: 'success',
          nextStep: 'You are eligible for council opportunity referrals. Manage your profile and public listing choice anytime.',
        };
      case 'declined':
        return {
          label: 'Declined — see reason; you can request a human review',
          tone: 'danger',
          nextStep: 'Read the decline reason in your timeline. If you believe something was missed, submit a human review request below.',
        };
    }
  }

  function listingMeta(record: CreativeRecordDetail): { label: string; tone: BadgeTone } {
    if (record.isListed) {
      return { label: 'Listed in directory', tone: 'success' };
    }
    if (record.optedIn) {
      return { label: 'Listing pending review', tone: 'warning' };
    }
    return { label: 'Not listed (private)', tone: 'neutral' };
  }

  function formatTimestamp(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso;
    return parsed.toLocaleString('en-PH', {
      dateStyle: 'medium',
      timeStyle: 'short',
    });
  }

  function formatAction(action: string): string {
    return action.replace(/_/g, ' ');
  }

  async function loadHome() {
    loading = true;
    errorMessage = null;
    try {
      home = await api.myRecord();
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load your creative home status right now.';
    } finally {
      loading = false;
    }
  }

  function startNewApplication() {
    intakeDraft.reset();
    if (auth.user?.displayName) {
      intakeDraft.data.displayName = auth.user.displayName;
    }
    if (auth.user?.email) {
      intakeDraft.data.followupChannel = auth.user.email;
    }
    onNavigate('/apply');
  }

  function editForResubmit(record: CreativeRecordDetail) {
    intakeDraft.loadFromRecord(record);
    onNavigate('/apply');
  }

  const record = $derived(home?.record ?? null);
  const statusInfo = $derived(record ? appStatusMeta(record.appState) : null);
  const listingInfo = $derived(record ? listingMeta(record) : null);
  const hasOpenHumanReview = $derived(
    (home?.cases ?? []).some((c) => c.kind === 'human_review' && c.state === 'open'),
  );

  async function submitHumanReview(event: SubmitEvent) {
    event.preventDefault();
    if (!record) return;
    caseError = null;
    caseSuccess = null;

    if (!reviewReason.trim()) {
      caseError = 'Enter a short reason explaining what should be reviewed again.';
      return;
    }

    caseSubmitting = true;
    try {
      await api.createCase(record.id, {
        kind: 'human_review',
        reason: reviewReason.trim(),
      });
      reviewReason = '';
      caseSuccess = 'Human review request submitted to the council.';
      await loadHome();
    } catch (err) {
      caseError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to submit your human review request right now.';
    } finally {
      caseSubmitting = false;
    }
  }

  onMount(() => {
    void loadHome();
  });
</script>

<section class="public-stack" aria-labelledby="creative-home-heading">
  <header class="page-header">
    <p class="view-id">C01</p>
    <h1 id="creative-home-heading">My home</h1>
    <p class="lead">
      Welcome, {auth.user?.displayName ?? 'Creative'}. Check your application status, reference number, and next steps.
    </p>
  </header>

  {#if loading}
    <div class="public-card">
      <LoadingSkeleton lines={4} label="Loading your creative record…" />
    </div>
  {:else if errorMessage}
    <Notice tone="danger" role="alert" title="Could not load your home status">
      <p>{errorMessage}</p>
    </Notice>
  {:else if !record}
    <article class="public-card">
      <h2>Start your creative registration</h2>
      <p>
        You have not submitted a creative application yet. Register online in three short steps — no online portfolio or
        business permit required.
      </p>
      <div class="action-row">
        <button type="button" class="btn btn-primary" onclick={startNewApplication}>
          Start creative intake
        </button>
        <a class="btn btn-secondary" href="/opportunities" onclick={(e) => onNavigate('/opportunities', e)}>
          Browse opportunities
        </a>
      </div>
    </article>
  {:else if statusInfo && listingInfo}
    <article class="public-card status-card">
      <div class="status-badges">
        <Badge label={statusInfo.label} tone={statusInfo.tone} />
        <Badge label={listingInfo.label} tone={listingInfo.tone} />
        {#if record.updatePending}
          <Badge label="Update waiting for council review" tone="warning" />
        {/if}
        {#if record.duplicateFlag}
          <Badge label="Possible duplicate — council must resolve" tone="warning" />
        {/if}
      </div>

      <h2>Application summary</h2>
      <p>{statusInfo.nextStep}</p>

      <dl class="detail-list">
        <dt>Council reference</dt>
        <dd><strong>{record.councilReference ?? 'Assigned on receipt'}</strong></dd>
        <dt>Display name</dt>
        <dd>{record.displayName}</dd>
        <dt>Classification</dt>
        <dd>{record.domain} · {record.subsector}</dd>
        <dt>Specific practice</dt>
        <dd>{record.practice}</dd>
        <dt>General location</dt>
        <dd>{record.generalLocation}</dd>
        <dt>Last updated</dt>
        <dd>{formatTimestamp(record.updatedAt)}</dd>
      </dl>

      {#if record.updateReason}
        <Notice tone="warning" title="Council review note">
          <p>{record.updateReason}</p>
        </Notice>
      {/if}

      <div class="action-row">
        {#if record.appState === 'changes_requested'}
          <button type="button" class="btn btn-primary" onclick={() => editForResubmit(record)}>
            Edit and resubmit application
          </button>
        {/if}
        <a class="btn btn-secondary" href="/me/profile" onclick={(e) => onNavigate('/me/profile', e)}>
          Manage profile &amp; privacy
        </a>
        <a class="btn btn-secondary" href="/opportunities" onclick={(e) => onNavigate('/opportunities', e)}>
          Browse opportunities
        </a>
      </div>
    </article>

    {#if record.appState === 'declined'}
      <article class="public-card">
        <h2>Request a human review</h2>
        {#if caseSuccess}
          <Notice tone="success" title={caseSuccess} />
        {/if}
        {#if hasOpenHumanReview}
          <Notice tone="info" title="Human review already open">
            <p>Your human review request is currently open with the council.</p>
          </Notice>
        {:else}
          <p class="muted">
            Explain what should be reconsidered or clarified. A council reviewer will respond on your record.
          </p>
          {#if caseError}
            <Notice tone="danger" role="alert" title={caseError} />
          {/if}
          <form class="review-form" novalidate onsubmit={submitHumanReview}>
            <label class="field-inline" for="human-review-reason">
              <span>Reason for human review</span>
              <textarea
                id="human-review-reason"
                required
                bind:value={reviewReason}
                placeholder="Share context or details you want the council reviewer to check."
              ></textarea>
            </label>
            <div class="action-row">
              <button type="submit" class="btn btn-primary" disabled={caseSubmitting}>
                {caseSubmitting ? 'Submitting…' : 'Request human review'}
              </button>
            </div>
          </form>
        {/if}
      </article>
    {/if}

    <NotificationList {onNavigate} />

    {#if (home?.cases ?? []).length > 0}
      <section class="public-card" aria-labelledby="cases-heading">
        <h2 id="cases-heading">Support &amp; review cases</h2>
        <ul class="record-list">
          {#each home?.cases ?? [] as item (item.id)}
            <li>
              <div class="case-head">
                <strong>{formatAction(item.kind)}</strong>
                <Badge
                  label={item.state === 'open' ? 'Open' : 'Resolved'}
                  tone={item.state === 'open' ? 'warning' : 'success'}
                />
              </div>
              <p>{item.reason}</p>
              {#if item.resolutionNote}
                <p class="muted">Resolution: {item.resolutionNote}</p>
              {/if}
              <p class="muted">Opened: {formatTimestamp(item.createdAt)}</p>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <section class="public-card" aria-labelledby="timeline-heading">
      <h2 id="timeline-heading">Status timeline</h2>
      {#if (home?.history ?? []).length === 0}
        <EmptyState
          title="No timeline entries recorded yet."
          body="Status changes and council review notes will appear here once your application is processed."
        />
      {:else}
        <ul class="record-list">
          {#each home?.history ?? [] as ev (ev.id)}
            <li>
              <div class="case-head">
                <strong>{formatAction(ev.action)}</strong>
                <span class="muted">{formatTimestamp(ev.createdAt)}</span>
              </div>
              {#if ev.fromState || ev.toState}
                <p class="muted">
                  {ev.fromState ?? 'initial'} → {ev.toState ?? 'unchanged'} ({ev.actorRole})
                </p>
              {/if}
              {#if ev.reason}
                <p>{ev.reason}</p>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
</section>

<style>
  .status-card {
    display: grid;
    gap: var(--space-4);
  }

  .status-badges {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .review-form {
    display: grid;
    gap: var(--space-3);
  }

  .case-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .detail-list {
    margin: 0;
    display: grid;
    gap: 0;
  }

  .detail-list dt {
    padding-top: var(--space-2);
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--color-ink-muted);
  }

  .detail-list dd {
    margin: 0;
    padding-bottom: var(--space-2);
    border-bottom: 1px solid var(--color-divider);
    overflow-wrap: anywhere;
  }

  .detail-list dd:last-of-type {
    border-bottom: 0;
    padding-bottom: 0;
  }

  @media (min-width: 640px) {
    .detail-list {
      grid-template-columns: 12rem minmax(0, 1fr);
      align-items: baseline;
    }

    .detail-list dt {
      padding: var(--space-2) var(--space-3) var(--space-2) 0;
      border-bottom: 1px solid var(--color-divider);
    }

    .detail-list dt:last-of-type {
      border-bottom: 0;
    }

    .detail-list dd {
      padding: var(--space-2) 0;
    }
  }
</style>
