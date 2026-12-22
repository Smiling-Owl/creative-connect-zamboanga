<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type ReferralDto, type ReferralState } from '../lib/api';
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

  let referrals = $state<ReferralDto[]>([]);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let actionBusyId = $state<string | null>(null);
  let actionError = $state<string | null>(null);
  let actionSuccess = $state<string | null>(null);

  let withdrawReasons = $state<Record<string, string>>({});
  let correctionReasons = $state<Record<string, string>>({});

  function statusBadge(state: ReferralState): { label: string; tone: BadgeTone } {
    switch (state) {
      case 'interest':
        return { label: 'Interest sent — waiting for council review', tone: 'info' };
      case 'under_review':
        return { label: 'Council reviewing suitability', tone: 'info' };
      case 'offered':
        return { label: 'Place offered — please respond', tone: 'warning' };
      case 'not_selected':
        return { label: 'Not selected this time', tone: 'neutral' };
      case 'accepted':
        return { label: 'Accepted — waiting for council confirmation', tone: 'info' };
      case 'declined':
        return { label: 'You declined this offer', tone: 'neutral' };
      case 'confirmed':
        return { label: 'Place confirmed — see instructions', tone: 'success' };
      case 'completed':
        return { label: 'Attended / completed (support received)', tone: 'success' };
      case 'did_not_attend':
        return { label: 'Did not attend', tone: 'neutral' };
      case 'awaiting_follow_up':
        return { label: 'Awaiting follow-up', tone: 'warning' };
      case 'cancelled':
        return { label: 'Cancelled — see reason', tone: 'danger' };
    }
  }

  const entries = $derived(
    referrals.map((ref) => ({
      ref,
      badge: statusBadge(ref.state),
      canWithdraw:
        ref.state === 'interest' ||
        ref.state === 'under_review' ||
        ref.state === 'offered' ||
        ref.state === 'accepted' ||
        ref.state === 'confirmed',
      canRequestCorrection:
        ref.state === 'completed' ||
        ref.state === 'did_not_attend' ||
        ref.state === 'awaiting_follow_up',
    })),
  );

  async function loadReferrals() {
    loading = true;
    loadError = null;
    try {
      referrals = await api.myReferrals();
    } catch (err) {
      loadError =
        err instanceof ApiClientError ? err.message : 'Unable to load your referrals right now.';
    } finally {
      loading = false;
    }
  }

  async function handleRespond(ref: ReferralDto, decision: 'accept' | 'decline') {
    actionBusyId = ref.id;
    actionError = null;
    actionSuccess = null;
    try {
      await api.respondReferral(ref.id, { decision });
      actionSuccess =
        decision === 'accept'
          ? `Accepted offer for "${ref.opportunityTitle}". Waiting for council confirmation.`
          : `Declined offer for "${ref.opportunityTitle}".`;
      await loadReferrals();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to record your response right now.';
    } finally {
      actionBusyId = null;
    }
  }

  async function handleWithdraw(event: SubmitEvent, ref: ReferralDto) {
    event.preventDefault();
    const reason = (withdrawReasons[ref.id] ?? '').trim();
    if (!reason) {
      actionError = 'Enter a short reason before withdrawing from this opportunity.';
      return;
    }
    actionBusyId = ref.id;
    actionError = null;
    actionSuccess = null;
    try {
      await api.withdrawReferral(ref.id, reason);
      withdrawReasons = { ...withdrawReasons, [ref.id]: '' };
      actionSuccess = `Withdrew from "${ref.opportunityTitle}".`;
      await loadReferrals();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to withdraw right now.';
    } finally {
      actionBusyId = null;
    }
  }

  async function handleOutcomeCorrection(event: SubmitEvent, ref: ReferralDto) {
    event.preventDefault();
    const reason = (correctionReasons[ref.id] ?? '').trim();
    if (!reason) {
      actionError = 'Enter a reason explaining what should be corrected on your attendance record.';
      return;
    }
    actionBusyId = ref.id;
    actionError = null;
    actionSuccess = null;
    try {
      await api.requestOutcomeCorrection(ref.id, reason);
      correctionReasons = { ...correctionReasons, [ref.id]: '' };
      actionSuccess = `Outcome correction request submitted for "${ref.opportunityTitle}".`;
      await loadReferrals();
    } catch (err) {
      actionError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to submit your outcome correction request right now.';
    } finally {
      actionBusyId = null;
    }
  }

  onMount(() => {
    void loadReferrals();
  });
</script>

<section class="public-stack" aria-labelledby="c03-heading">
  <header class="page-header">
    <p class="view-id">C03</p>
    <h1 id="c03-heading">My opportunities &amp; referrals</h1>
    <p class="lead">
      Track your opportunity interest, respond to council offers, read confirmation instructions, and request attendance
      corrections if needed.
    </p>
  </header>

  <div class="action-row">
    <a class="btn btn-secondary" href="/opportunities" onclick={(e) => onNavigate('/opportunities', e)}>
      Browse opportunities
    </a>
    <a class="btn btn-secondary" href="/me" onclick={(e) => onNavigate('/me', e)}>
      Back to my status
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
    <Notice tone="danger" role="alert" title="Could not load referrals">
      <p>{loadError}</p>
    </Notice>
  {/if}

  {#if loading}
    <div class="public-card">
      <LoadingSkeleton lines={4} label="Loading your referrals…" />
    </div>
  {:else if entries.length === 0}
    <EmptyState
      title="No referrals yet"
      body="Once your creative record is verified, you can express interest in published opportunities or accept council invitations here."
      actionLabel="Browse opportunities"
      onAction={() => onNavigate('/opportunities')}
    />
  {:else}
    <ul class="card-list">
      {#each entries as { ref, badge, canWithdraw, canRequestCorrection } (ref.id)}
        <li class="public-card ref-card">
          <div class="record-heading">
            <div>
              <h2>
                <a
                  href={`/opportunities/${ref.opportunityId}`}
                  onclick={(e) => onNavigate(`/opportunities/${ref.opportunityId}`, e)}
                >
                  {ref.opportunityTitle}
                </a>
              </h2>
              <p class="muted">
                Origin: {ref.origin === 'invitation' ? 'Council invitation' : 'Your interest'} · Opportunity status:
                {ref.opportunityState}
              </p>
            </div>
            <Badge label={badge.label} tone={badge.tone} />
          </div>

          {#if ref.practicalInstructions}
            <Notice tone="success" title="Confirmation instructions">
              <p>{ref.practicalInstructions}</p>
            </Notice>
          {/if}

          {#if ref.statusReason}
            <p class="muted">Reason / note: {ref.statusReason}</p>
          {/if}

          {#if ref.state === 'offered'}
            <div class="action-row">
              <button
                type="button"
                class="btn btn-primary"
                disabled={actionBusyId === ref.id}
                onclick={() => void handleRespond(ref, 'accept')}
              >
                Accept offer
              </button>
              <button
                type="button"
                class="btn btn-secondary"
                disabled={actionBusyId === ref.id}
                onclick={() => void handleRespond(ref, 'decline')}
              >
                Decline offer
              </button>
            </div>
          {/if}

          {#if canWithdraw}
            <form class="sub-form" novalidate onsubmit={(e) => void handleWithdraw(e, ref)}>
              <label class="field-inline" for={`withdraw-${ref.id}`}>
                <span>Withdraw from this opportunity (reason required)</span>
                <input
                  id={`withdraw-${ref.id}`}
                  type="text"
                  placeholder="e.g., Schedule conflict"
                  value={withdrawReasons[ref.id] ?? ''}
                  oninput={(e) => {
                    withdrawReasons = {
                      ...withdrawReasons,
                      [ref.id]: (e.currentTarget as HTMLInputElement).value,
                    };
                  }}
                />
              </label>
              <div class="action-row">
                <button type="submit" class="btn btn-secondary" disabled={actionBusyId === ref.id}>
                  Withdraw
                </button>
              </div>
            </form>
          {/if}

          {#if canRequestCorrection}
            <form class="sub-form" novalidate onsubmit={(e) => void handleOutcomeCorrection(e, ref)}>
              <label class="field-inline" for={`corr-${ref.id}`}>
                <span>Request attendance / outcome correction (reason required)</span>
                <input
                  id={`corr-${ref.id}`}
                  type="text"
                  placeholder="Explain what should be corrected."
                  value={correctionReasons[ref.id] ?? ''}
                  oninput={(e) => {
                    correctionReasons = {
                      ...correctionReasons,
                      [ref.id]: (e.currentTarget as HTMLInputElement).value,
                    };
                  }}
                />
              </label>
              <div class="action-row">
                <button type="submit" class="btn btn-secondary" disabled={actionBusyId === ref.id}>
                  Request outcome correction
                </button>
              </div>
            </form>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  <NotificationList {onNavigate} />
</section>

<style>
  .ref-card,
  .sub-form {
    display: grid;
    gap: var(--space-3);
  }

  .sub-form {
    padding-top: var(--space-3);
    border-top: 1px solid var(--color-divider);
  }
</style>
