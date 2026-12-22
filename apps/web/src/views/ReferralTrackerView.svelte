<script lang="ts">
  import {
    api,
    ApiClientError,
    type OpportunityReferralsResponse,
    type ReferralDto,
    type ReferralState,
  } from '../lib/api';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge, { type BadgeTone } from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';

  interface Props {
    opportunityId: string;
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { opportunityId, onNavigate }: Props = $props();

  let data = $state<OpportunityReferralsResponse | null>(null);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let actionBusy = $state(false);
  let actionError = $state<string | null>(null);
  let actionSuccess = $state<string | null>(null);

  let selectedCandidateId = $state('');
  let notSelectedReasons = $state<Record<string, string>>({});
  let confirmInstructions = $state<Record<string, string>>({});
  let outcomeReasons = $state<Record<string, string>>({});

  function referralBadge(state: ReferralState): { label: string; tone: BadgeTone } {
    switch (state) {
      case 'interest':
        return { label: 'Interest sent — waiting for council review', tone: 'info' };
      case 'under_review':
        return { label: 'Council reviewing suitability', tone: 'info' };
      case 'offered':
        return { label: 'Place offered — awaiting creative response', tone: 'warning' };
      case 'not_selected':
        return { label: 'Not selected this time', tone: 'neutral' };
      case 'accepted':
        return { label: 'Accepted — waiting for council confirmation', tone: 'info' };
      case 'declined':
        return { label: 'Offer declined by creative', tone: 'neutral' };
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

  const availableCandidates = $derived(
    (data?.candidates ?? []).filter((candidate) => !candidate.hasReferral),
  );

  const referralEntries = $derived(
    (data?.referrals ?? []).map((ref) => ({
      ref,
      badge: referralBadge(ref.state),
      needsOutcomeReason: ref.state === 'completed' || ref.state === 'did_not_attend',
      canRecordOutcome:
        ref.state === 'confirmed' ||
        ref.state === 'awaiting_follow_up' ||
        ref.state === 'completed' ||
        ref.state === 'did_not_attend',
    })),
  );

  async function loadTracker(id: string) {
    loading = true;
    loadError = null;
    try {
      data = await api.opportunityReferrals(id);
    } catch (err) {
      loadError =
        err instanceof ApiClientError ? err.message : 'Unable to load referral tracker right now.';
    } finally {
      loading = false;
    }
  }

  async function runAction(fn: () => Promise<void>, successText: string) {
    actionBusy = true;
    actionError = null;
    actionSuccess = null;
    try {
      await fn();
      actionSuccess = successText;
      await loadTracker(opportunityId);
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to complete that referral action.';
    } finally {
      actionBusy = false;
    }
  }

  async function handleInvite(event: SubmitEvent) {
    event.preventDefault();
    if (!selectedCandidateId) {
      actionError = 'Choose a verified creative to invite.';
      return;
    }
    await runAction(async () => {
      await api.inviteCreative(opportunityId, selectedCandidateId);
      selectedCandidateId = '';
    }, 'Invitation sent to creative.');
  }

  async function handleReview(
    ref: ReferralDto,
    decision: 'under_review' | 'offer' | 'not_selected',
  ) {
    const reason = (notSelectedReasons[ref.id] ?? '').trim();
    if (decision === 'not_selected' && !reason) {
      actionError = 'Enter a reason before marking a referral as Not selected.';
      return;
    }
    await runAction(async () => {
      await api.reviewReferral(ref.id, {
        decision,
        ...(decision === 'not_selected' ? { reason } : {}),
      });
      if (decision === 'not_selected') {
        notSelectedReasons = { ...notSelectedReasons, [ref.id]: '' };
      }
    }, `Referral updated (${decision.replace(/_/g, ' ')}).`);
  }

  async function handleConfirm(event: SubmitEvent, ref: ReferralDto) {
    event.preventDefault();
    const instructions = (confirmInstructions[ref.id] ?? '').trim();
    if (!instructions) {
      actionError = 'Enter practical instructions before confirming a place.';
      return;
    }
    await runAction(async () => {
      await api.confirmReferral(ref.id, instructions);
      confirmInstructions = { ...confirmInstructions, [ref.id]: '' };
    }, 'Place confirmed and practical instructions saved.');
  }

  async function handleOutcome(
    ref: ReferralDto,
    outcome: 'completed' | 'did_not_attend' | 'awaiting_follow_up',
    needsReason: boolean,
  ) {
    const reason = (outcomeReasons[ref.id] ?? '').trim();
    if (needsReason && !reason) {
      actionError = 'Enter a reason when correcting an already-recorded outcome.';
      return;
    }
    await runAction(async () => {
      await api.recordReferralOutcome(ref.id, {
        outcome,
        ...(reason ? { reason } : {}),
      });
      outcomeReasons = { ...outcomeReasons, [ref.id]: '' };
    }, 'Support outcome recorded.');
  }

  const capPct = $derived(
    data && data.opportunity.capacity > 0
      ? Math.min(100, Math.round((data.opportunity.usedPlaces / data.opportunity.capacity) * 100))
      : 0,
  );

  $effect(() => {
    void loadTracker(opportunityId);
  });
</script>

<section class="public-stack" aria-labelledby="m05-heading">
  <header class="page-header">
    <p class="view-id">M05</p>
    <h1 id="m05-heading">{data ? `Referral tracker · ${data.opportunity.title}` : 'Referral tracker'}</h1>
    <p class="lead">
      Invite verified creatives (including private records), review interest, confirm places within capacity, and record
      support attendance outcomes.
    </p>
  </header>

  <div class="action-row">
    <a
      class="btn btn-secondary"
      href="/council/opportunities"
      onclick={(e) => onNavigate('/council/opportunities', e)}
    >
      Back to opportunities
    </a>
  </div>

  {#if actionSuccess}
    <Notice tone="success" title={actionSuccess} />
  {/if}
  {#if actionError}
    <Notice tone="danger" role="alert" title="Action could not be completed">
      <p>{actionError}</p>
    </Notice>
  {/if}

  {#if loading}
    <div class="public-card">
      <LoadingSkeleton lines={4} label="Loading referral roster…" />
    </div>
  {:else if loadError}
    <Notice tone="danger" role="alert" title="Could not load referral tracker">
      <p>{loadError}</p>
    </Notice>
  {:else if data}
    <article class="public-card capacity-card">
      <div class="capacity-head">
        <div>
          <h2>Capacity &amp; status</h2>
          <p class="muted">
            Status: <strong>{data.opportunity.state}</strong> · Deadline: {data.opportunity.deadlineDate}
          </p>
        </div>
        <div class="capacity-figures">
          <span class="figure-value">{data.opportunity.usedPlaces} / {data.opportunity.capacity}</span>
          <span class="figure-label">
            places used ({data.opportunity.remainingPlaces} remaining)
          </span>
        </div>
      </div>
      <div
        class="capacity-meter"
        role="progressbar"
        aria-label="Confirmed places capacity"
        aria-valuemin={0}
        aria-valuemax={data.opportunity.capacity}
        aria-valuenow={data.opportunity.usedPlaces}
      >
        <div class="capacity-meter-fill" style:width={`${capPct}%`}></div>
      </div>
    </article>

    <form class="public-card tracker-panel" novalidate onsubmit={handleInvite}>
      <h2>Invite verified creative</h2>
      <p class="muted">
        Verified creatives are eligible for council invitations whether their public directory listing is on or private.
        Duplicate-linked aliases are excluded.
      </p>

      {#if data.opportunity.state !== 'published' || data.opportunity.remainingPlaces <= 0}
        <p class="muted">
          Invitations are available only while this opportunity is published and has remaining capacity.
        </p>
      {:else if availableCandidates.length === 0}
        <p class="muted">All eligible verified creatives already have a referral for this opportunity.</p>
      {:else}
        <label class="field-inline" for="m05-candidate">
          <span>Verified creative</span>
          <select id="m05-candidate" bind:value={selectedCandidateId}>
            <option value="">Select a verified creative</option>
            {#each availableCandidates as c (c.recordId)}
              <option value={c.recordId}>
                {c.councilReference ?? 'No ref'} · {c.displayName} ({c.domain} · {c.generalLocation} ·
                {c.isListed ? 'Listed' : 'Private'})
              </option>
            {/each}
          </select>
        </label>
        <div class="action-row">
          <button type="submit" class="btn btn-primary" disabled={actionBusy}>
            Send invitation
          </button>
        </div>
      {/if}
    </form>

    <section class="public-card tracker-panel" aria-labelledby="m05-roster-heading">
      <h2 id="m05-roster-heading">Referral roster ({referralEntries.length})</h2>
      {#if referralEntries.length === 0}
        <EmptyState
          title="No creatives have expressed interest or been invited yet."
          body="Use the invitation form above to invite a verified creative, or wait for creatives to express interest."
        />
      {:else}
        <div class="referral-list">
          {#each referralEntries as { ref, badge, needsOutcomeReason, canRecordOutcome } (ref.id)}
            <article class="tracker-panel">
              <div class="record-heading">
                <div>
                  <h3>
                    {ref.creativeCouncilReference ?? 'No ref'} · {ref.creativeDisplayName}
                  </h3>
                  <p class="muted">Origin: {ref.origin}</p>
                </div>
                <Badge label={badge.label} tone={badge.tone} />
              </div>

              {#if ref.practicalInstructions}
                <p><strong>Practical instructions:</strong> {ref.practicalInstructions}</p>
              {/if}
              {#if ref.statusReason}
                <p class="muted">Note / reason: {ref.statusReason}</p>
              {/if}

              {#if ref.state === 'interest' || ref.state === 'under_review'}
                <div class="action-row">
                  {#if ref.state === 'interest'}
                    <button
                      type="button"
                      class="btn btn-secondary"
                      disabled={actionBusy}
                      onclick={() => void handleReview(ref, 'under_review')}
                    >
                      Start review
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="btn btn-primary"
                    disabled={actionBusy || data.opportunity.remainingPlaces <= 0}
                    onclick={() => void handleReview(ref, 'offer')}
                  >
                    Offer place
                  </button>
                </div>

                <label class="field-inline" for={`ns-reason-${ref.id}`}>
                  <span>Reason if not selected (required for Not selected)</span>
                  <input
                    id={`ns-reason-${ref.id}`}
                    type="text"
                    value={notSelectedReasons[ref.id] ?? ''}
                    oninput={(e) => {
                      notSelectedReasons = {
                        ...notSelectedReasons,
                        [ref.id]: (e.currentTarget as HTMLInputElement).value,
                      };
                    }}
                  />
                </label>
                <div class="action-row">
                  <button
                    type="button"
                    class="btn btn-secondary"
                    disabled={actionBusy}
                    onclick={() => void handleReview(ref, 'not_selected')}
                  >
                    Mark not selected
                  </button>
                </div>
              {/if}

              {#if ref.state === 'accepted'}
                <form class="tracker-panel" novalidate onsubmit={(e) => void handleConfirm(e, ref)}>
                  <label class="field-inline" for={`confirm-inst-${ref.id}`}>
                    <span>Practical instructions for confirmed creative (required)</span>
                    <textarea
                      id={`confirm-inst-${ref.id}`}
                      required
                      placeholder="Venue, arrival time, materials to bring, or contact person."
                      value={confirmInstructions[ref.id] ?? ''}
                      oninput={(e) => {
                        confirmInstructions = {
                          ...confirmInstructions,
                          [ref.id]: (e.currentTarget as HTMLTextAreaElement).value,
                        };
                      }}
                    ></textarea>
                  </label>
                  <div class="action-row">
                    <button
                      type="submit"
                      class="btn btn-primary"
                      disabled={actionBusy || data.opportunity.remainingPlaces <= 0}
                    >
                      Confirm place
                    </button>
                  </div>
                </form>
              {/if}

              {#if canRecordOutcome}
                <div class="tracker-panel">
                  <label class="field-inline" for={`outcome-reason-${ref.id}`}>
                    <span>
                      {needsOutcomeReason
                        ? 'Correction reason (required when changing an existing outcome)'
                        : 'Outcome note (optional)'}
                    </span>
                    <input
                      id={`outcome-reason-${ref.id}`}
                      type="text"
                      value={outcomeReasons[ref.id] ?? ''}
                      oninput={(e) => {
                        outcomeReasons = {
                          ...outcomeReasons,
                          [ref.id]: (e.currentTarget as HTMLInputElement).value,
                        };
                      }}
                    />
                  </label>
                  <div class="action-row">
                    <button
                      type="button"
                      class="btn btn-primary"
                      disabled={actionBusy}
                      onclick={() => void handleOutcome(ref, 'completed', needsOutcomeReason)}
                    >
                      Attended / completed (support received)
                    </button>
                    <button
                      type="button"
                      class="btn btn-secondary"
                      disabled={actionBusy}
                      onclick={() => void handleOutcome(ref, 'did_not_attend', needsOutcomeReason)}
                    >
                      Did not attend
                    </button>
                    <button
                      type="button"
                      class="btn btn-secondary"
                      disabled={actionBusy}
                      onclick={() =>
                        void handleOutcome(ref, 'awaiting_follow_up', needsOutcomeReason)}
                    >
                      Awaiting follow-up
                    </button>
                  </div>
                </div>
              {/if}
            </article>
          {/each}
        </div>
      {/if}
    </section>
  {/if}
</section>

<style>
  .capacity-card {
    display: grid;
    gap: var(--space-3);
  }

  .capacity-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
  }

  .capacity-figures {
    text-align: right;
  }

  .capacity-meter {
    height: 10px;
    width: 100%;
    border-radius: 999px;
    background: var(--color-track);
    overflow: hidden;
  }

  .capacity-meter-fill {
    height: 100%;
    border-radius: 999px;
    background: var(--color-accent);
  }

  .tracker-panel {
    display: grid;
    gap: var(--space-3);
  }
</style>
