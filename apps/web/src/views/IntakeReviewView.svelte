<script lang="ts">
  import { tick } from 'svelte';
  import { api, ApiClientError } from '../lib/api';
  import { auth } from '../lib/auth.svelte';
  import {
    intakeDraft,
    parseCommaList,
    projectDraftPreview,
    validateFullDraft,
    type IntakeFieldError,
    type IntakeStep,
  } from '../lib/intakeDraft.svelte';
  import { defaultRouteForRole, router, type RoutePath } from '../lib/router.svelte';
  import { offlineQueue } from '../lib/offlineQueue.svelte';
  import Notice from '../components/Notice.svelte';
  import PublicProfileCard from '../components/PublicProfileCard.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  let submitting = $state(false);
  let submitError = $state<string | null>(null);
  let validationErrors = $state<IntakeFieldError[]>([]);
  let errorSummaryEl = $state<HTMLDivElement | null>(null);

  const previewProfile = $derived(projectDraftPreview(intakeDraft.data));
  const skillsList = $derived(parseCommaList(intakeDraft.data.skillsText));
  const interestsList = $derived(parseCommaList(intakeDraft.data.interestsText));

  function editStep(step: IntakeStep) {
    intakeDraft.setStep(step);
    onNavigate('/apply');
  }

  async function focusErrors() {
    await tick();
    errorSummaryEl?.focus();
  }

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    submitError = null;

    const errors = validateFullDraft(intakeDraft.data, auth.role);
    if (!intakeDraft.data.acknowledgedInfoUse) {
      errors.push({
        fieldId: 'review-ack-info',
        message: 'Confirm that you understand how the council uses this information.',
      });
    }

    validationErrors = errors;
    if (errors.length > 0) {
      await focusErrors();
      return;
    }

    submitting = true;
    const isCoordinator = auth.role === 'coordinator';
    const isOffline = typeof navigator !== 'undefined' && !navigator.onLine;

    if (isCoordinator && isOffline) {
      try {
        if (auth.user) {
          await offlineQueue.load(auth.user.id);
        }
        await offlineQueue.enqueue({
          kind: intakeDraft.data.editingRecordId ? 'correction' : 'new_application',
          payload: intakeDraft.toIntakePayload(),
          targetRecordId: intakeDraft.data.editingRecordId ?? undefined,
          baseVersion: intakeDraft.data.editingVersion ?? undefined,
        });
        intakeDraft.reset();
        onNavigate('/coordinator');
        return;
      } finally {
        submitting = false;
      }
    }

    try {
      if (intakeDraft.data.editingRecordId) {
        await api.updateRecord(intakeDraft.data.editingRecordId, intakeDraft.toUpdatePayload());
      } else {
        await api.createRecord(intakeDraft.toIntakePayload());
      }
      const pendingOpp = router.pendingOpportunityId;
      intakeDraft.reset();
      if (pendingOpp) {
        router.clearPendingOpportunity();
        onNavigate(`/opportunities/${pendingOpp}`);
      } else {
        onNavigate(defaultRouteForRole(auth.role));
      }
    } catch (err) {
      if (isCoordinator && !(err instanceof ApiClientError)) {
        if (auth.user) {
          await offlineQueue.load(auth.user.id);
        }
        await offlineQueue.enqueue({
          kind: intakeDraft.data.editingRecordId ? 'correction' : 'new_application',
          payload: intakeDraft.toIntakePayload(),
          targetRecordId: intakeDraft.data.editingRecordId ?? undefined,
          baseVersion: intakeDraft.data.editingVersion ?? undefined,
        });
        intakeDraft.reset();
        onNavigate('/coordinator');
        return;
      }
      submitError =
        err instanceof ApiClientError
          ? err.message
          : 'Could not submit your application right now. Please try again.';
      await focusErrors();
    } finally {
      submitting = false;
    }
  }
</script>

<section class="intake-layout" aria-labelledby="review-heading">
  <header class="page-header">
    <p class="view-id">R02</p>
    <h1 id="review-heading">Review, privacy choices &amp; submit</h1>
    <p class="lead">
      Check your details, choose whether to opt into public directory listing, and preview what the public would see.
    </p>
  </header>

  {#if submitError || validationErrors.length > 0}
    <div class="notice notice-danger" role="alert" tabindex="-1" bind:this={errorSummaryEl}>
      <p class="notice-title">Please review before submitting</p>
      {#if submitError}
        <p>{submitError}</p>
      {/if}
      {#if validationErrors.length > 0}
        <ul class="error-summary-list">
          {#each validationErrors as err (err.fieldId)}
            <li>{err.message}</li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}

  <div class="public-card readback-group">
    <div class="readback-head">
      <h2>Step 1: Identity &amp; follow-up</h2>
      <button type="button" class="btn btn-secondary" onclick={() => editStep(1)}>Edit step 1</button>
    </div>
    <dl class="compact-readback">
      <dt>Display name</dt>
      <dd>{intakeDraft.data.displayName || '—'}</dd>
      <dt>Full name (private)</dt>
      <dd>{intakeDraft.data.legalName || '—'}</dd>
      <dt>Follow-up arrangement</dt>
      <dd>
        {intakeDraft.data.followupMode === 'coordinator_mediated'
          ? 'Coordinator-mediated follow-up'
          : `Own channel: ${intakeDraft.data.followupChannel || '—'}`}
      </dd>
    </dl>
  </div>

  <div class="public-card readback-group">
    <div class="readback-head">
      <h2>Step 2: Practice, skills &amp; location</h2>
      <button type="button" class="btn btn-secondary" onclick={() => editStep(2)}>Edit step 2</button>
    </div>
    <dl class="compact-readback">
      <dt>Creative domain</dt>
      <dd>{intakeDraft.data.domain || '—'}</dd>
      <dt>Creative sub-sector</dt>
      <dd>{intakeDraft.data.subsector || '—'}</dd>
      <dt>Specific practice</dt>
      <dd>{intakeDraft.data.practice || '—'}</dd>
      <dt>Skills</dt>
      <dd>{skillsList.length > 0 ? skillsList.join(', ') : '—'}</dd>
      <dt>General location</dt>
      <dd>{intakeDraft.data.generalLocation || '—'}</dd>
      <dt>Interests</dt>
      <dd>{interestsList.length > 0 ? interestsList.join(', ') : 'None listed'}</dd>
    </dl>
  </div>

  <div class="public-card readback-group">
    <div class="readback-head">
      <h2>Step 3: Work evidence</h2>
      <button type="button" class="btn btn-secondary" onclick={() => editStep(3)}>Edit step 3</button>
    </div>
    <ul class="record-list">
      {#each intakeDraft.data.evidenceItems as item (item.id)}
        <li>
          <strong>{item.label || 'Untitled sample'}</strong> ({item.kind}) —
          {item.approvedForPublic ? 'Approved for public preview' : 'Private for council review only'}
          <p class="muted">{item.summary || 'No description entered yet'}</p>
        </li>
      {/each}
    </ul>
  </div>

  <form class="public-card review-choices" novalidate onsubmit={handleSubmit}>
    <h2>Information use &amp; public listing choice</h2>

    <Notice tone="info" title="How your information is used">
      <p>
        The Zamboanga City Creative Council uses your private record only for verification, follow-up, and opportunity
        referrals. Registration is not a business permit, not a certification, and does not guarantee work.
      </p>
    </Notice>

    <label class="check-field" for="review-ack-info">
      <input
        id="review-ack-info"
        type="checkbox"
        bind:checked={intakeDraft.data.acknowledgedInfoUse}
      />
      <span>
        <strong>Required:</strong> I understand how my information will be used for council review and referrals.
      </span>
    </label>

    <label class="check-field" for="review-opt-in">
      <input id="review-opt-in" type="checkbox" bind:checked={intakeDraft.data.optedIn} />
      <span>
        <strong>Optional (off by default):</strong> I want my allow-listed profile to be listed in the public creative
        directory once verified and approved. Leaving this unchecked keeps my profile private without affecting
        referrals.
      </span>
    </label>

    <section class="preview-frame" aria-labelledby="public-preview-heading">
      <h3 id="public-preview-heading">Public directory preview</h3>
      <p class="muted">
        {#if intakeDraft.data.optedIn}
          Only the fields below will appear publicly after council verification and public-content approval. Your full
          name, contact channel, and unapproved work samples are excluded.
        {:else}
          Currently set to <strong>private (not listed in directory)</strong>. If you opt in later, only the allow-listed
          fields below would be shown.
        {/if}
      </p>
      <PublicProfileCard profile={previewProfile} showInquiryRoute={true} />
    </section>

    <div class="action-row">
      <button type="button" class="btn btn-secondary" onclick={() => editStep(3)}>Back to intake</button>
      <button type="submit" class="btn btn-primary" disabled={submitting}>
        {submitting
          ? 'Submitting…'
          : intakeDraft.data.editingRecordId
            ? 'Save & resubmit application'
            : 'Submit application'}
      </button>
    </div>
  </form>
</section>

<style>
  .intake-layout {
    display: grid;
    gap: var(--space-5);
    max-width: var(--reading-max);
  }

  .readback-group {
    display: grid;
    gap: var(--space-3);
  }

  .readback-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .readback-head h2 {
    margin: 0;
  }

  .compact-readback {
    margin: 0;
    display: grid;
    gap: 0;
  }

  .compact-readback dt {
    padding-top: var(--space-2);
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--color-ink-muted);
  }

  .compact-readback dd {
    margin: 0;
    padding-bottom: var(--space-2);
    border-bottom: 1px solid var(--color-divider);
    overflow-wrap: anywhere;
  }

  .compact-readback dd:last-of-type {
    border-bottom: 0;
    padding-bottom: 0;
  }

  @media (min-width: 640px) {
    .compact-readback {
      grid-template-columns: 12rem minmax(0, 1fr);
      align-items: baseline;
    }

    .compact-readback dt {
      padding: var(--space-2) var(--space-3) var(--space-2) 0;
      border-bottom: 1px solid var(--color-divider);
    }

    .compact-readback dt:last-of-type {
      border-bottom: 0;
    }

    .compact-readback dd {
      padding: var(--space-2) 0;
    }
  }

  .review-choices {
    display: grid;
    gap: var(--space-4);
  }

  .review-choices :global(.check-field) {
    min-height: var(--tap-min);
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    padding: var(--space-3);
    border: 1px solid var(--color-divider);
    border-radius: var(--radius);
    background: var(--color-surface);
    cursor: pointer;
  }

  .review-choices :global(.check-field:hover) {
    background: var(--color-surface-muted);
  }

  .review-choices :global(.check-field input) {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 2px 0 0;
    accent-color: var(--color-accent);
  }

  .preview-frame {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-4);
    border-radius: var(--radius-md);
    background: var(--color-surface-muted);
    border: 1px solid var(--color-divider);
  }

  .preview-frame h3,
  .preview-frame > p {
    margin: 0;
  }

  .error-summary-list {
    margin: var(--space-2) 0 0;
    padding-left: 1.25rem;
  }
</style>
