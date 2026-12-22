<script lang="ts">
  import { tick } from 'svelte';
  import {
    api,
    ApiClientError,
    type CouncilOpportunityDto,
    type PublicOpportunity,
  } from '../lib/api';
  import type { RoutePath } from '../lib/router.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';
  import OpportunityDetail from '../components/OpportunityDetail.svelte';

  interface Props {
    opportunityId?: string;
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { opportunityId, onNavigate }: Props = $props();

  let existing = $state<CouncilOpportunityDto | null>(null);
  let loading = $state(false);
  let saving = $state(false);
  let errorMessage = $state<string | null>(null);
  let errorEl = $state<HTMLDivElement | null>(null);

  let title = $state('');
  let kind = $state('Workshop');
  let providerName = $state('');
  let description = $state('');
  let eligibility = $state('');
  let cost = $state('Free');
  let capacity = $state(10);
  let deadlineDate = $state('');
  let deliveryLocation = $state('');
  let ownerName = $state('');
  let nextStep = $state('');
  let contactRoute = $state('');

  const isPublished = $derived(existing?.state === 'published');
  const materialChangeDetected = $derived(
    existing !== null &&
      existing.state === 'published' &&
      (deadlineDate !== existing.deadlineDate ||
        deliveryLocation.trim() !== existing.deliveryLocation ||
        cost.trim() !== existing.cost),
  );

  const previewOpportunity = $derived<PublicOpportunity>({
    id: existing?.id ?? 'preview',
    title: title.trim() || 'Untitled opportunity',
    kind: kind.trim() || 'Workshop',
    providerName: providerName.trim() || 'Provider not entered',
    description: description.trim() || 'Description preview will appear here.',
    eligibility: eligibility.trim() || 'Eligibility not entered',
    cost: cost.trim() || 'Free',
    capacity: Number.isFinite(capacity) && capacity >= 1 ? capacity : 1,
    deadlineDate: deadlineDate || 'YYYY-MM-DD',
    deliveryLocation: deliveryLocation.trim() || 'Location / mode not entered',
    nextStep: nextStep.trim() || 'Next step not entered',
    contactRoute: contactRoute.trim() || 'Council contact route not entered',
    state: existing?.state ?? 'draft',
  });

  async function loadOpportunity(id: string) {
    loading = true;
    errorMessage = null;
    try {
      const opp = await api.councilOpportunity(id);
      existing = opp;
      title = opp.title;
      kind = opp.kind;
      providerName = opp.providerName;
      description = opp.description;
      eligibility = opp.eligibility;
      cost = opp.cost;
      capacity = opp.capacity;
      deadlineDate = opp.deadlineDate;
      deliveryLocation = opp.deliveryLocation;
      ownerName = opp.ownerName;
      nextStep = opp.nextStep;
      contactRoute = opp.contactRoute;
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError ? err.message : 'Could not load this opportunity.';
    } finally {
      loading = false;
    }
  }

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    errorMessage = null;

    if (
      !title.trim() ||
      !kind.trim() ||
      !providerName.trim() ||
      !description.trim() ||
      !eligibility.trim() ||
      !cost.trim() ||
      !deadlineDate.trim() ||
      !deliveryLocation.trim() ||
      !ownerName.trim() ||
      !nextStep.trim() ||
      !contactRoute.trim() ||
      !Number.isInteger(Number(capacity)) ||
      Number(capacity) < 1
    ) {
      errorMessage = 'Complete all required opportunity fields and set capacity to at least 1.';
      await tick();
      errorEl?.focus();
      return;
    }

    saving = true;
    try {
      const payload = {
        title: title.trim(),
        kind: kind.trim(),
        providerName: providerName.trim(),
        description: description.trim(),
        eligibility: eligibility.trim(),
        cost: cost.trim(),
        capacity: Number(capacity),
        deadlineDate: deadlineDate.trim(),
        deliveryLocation: deliveryLocation.trim(),
        ownerName: ownerName.trim(),
        nextStep: nextStep.trim(),
        contactRoute: contactRoute.trim(),
      };
      if (opportunityId) {
        await api.updateOpportunity(opportunityId, payload);
      } else {
        await api.createOpportunity(payload);
      }
      onNavigate('/council/opportunities');
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError ? err.message : 'Unable to save opportunity right now.';
      await tick();
      errorEl?.focus();
    } finally {
      saving = false;
    }
  }

  $effect(() => {
    if (opportunityId) {
      void loadOpportunity(opportunityId);
    } else {
      existing = null;
    }
  });
</script>

<section class="public-stack" aria-labelledby="m04-heading">
  <header class="page-header">
    <p class="view-id">M04</p>
    <h1 id="m04-heading">{opportunityId ? 'Edit opportunity' : 'Create opportunity'}</h1>
    <p class="lead">
      Define clear eligibility, capacity, dates, and practical next steps. Review the live public preview before saving.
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

  {#if isPublished}
    <Notice tone="warning" title="Published opportunity edit notice">
      <p>
        Changing <strong>deadline</strong>, <strong>location/mode</strong>, or <strong>cost</strong> on a published
        opportunity will return any currently confirmed referrals back to <strong>accepted</strong> so they can be
        re-confirmed with updated details.
      </p>
    </Notice>
  {/if}

  {#if loading}
    <div class="public-card">
      <LoadingSkeleton lines={6} label="Loading opportunity details…" />
    </div>
  {:else}
    <form class="public-card editor-form" novalidate onsubmit={handleSubmit}>
      <h2>Opportunity details</h2>

      {#if errorMessage}
        <div class="notice notice-danger" role="alert" tabindex="-1" bind:this={errorEl}>
          <p class="notice-title">Please check the form</p>
          <p>{errorMessage}</p>
        </div>
      {/if}

      <label class="field-inline" for="opp-title">
        <span>Title</span>
        <input id="opp-title" type="text" required bind:value={title} />
      </label>

      <label class="field-inline" for="opp-kind">
        <span>Opportunity type</span>
        <input id="opp-kind" type="text" required placeholder="e.g., Workshop, Exhibition, Clinic" bind:value={kind} />
      </label>

      <label class="field-inline" for="opp-provider">
        <span>Provider name</span>
        <input id="opp-provider" type="text" required bind:value={providerName} />
      </label>

      <label class="field-inline" for="opp-description">
        <span>Description</span>
        <textarea id="opp-description" required bind:value={description}></textarea>
      </label>

      <label class="field-inline" for="opp-eligibility">
        <span>Eligibility summary</span>
        <textarea id="opp-eligibility" required bind:value={eligibility}></textarea>
      </label>

      <label class="field-inline" for="opp-cost">
        <span>Cost</span>
        <input id="opp-cost" type="text" required placeholder="e.g., Free (materials provided)" bind:value={cost} />
      </label>

      <label class="field-inline" for="opp-capacity">
        <span>Capacity (maximum confirmed places)</span>
        <input
          id="opp-capacity"
          type="number"
          min={existing ? Math.max(1, existing.usedPlaces) : 1}
          step="1"
          required
          bind:value={capacity}
        />
      </label>

      <label class="field-inline" for="opp-deadline">
        <span>Deadline date (YYYY-MM-DD)</span>
        <input id="opp-deadline" type="date" required bind:value={deadlineDate} />
      </label>

      <label class="field-inline" for="opp-location">
        <span>Location / delivery mode</span>
        <input id="opp-location" type="text" required bind:value={deliveryLocation} />
      </label>

      <label class="field-inline" for="opp-owner">
        <span>Council owner / desk name</span>
        <input id="opp-owner" type="text" required bind:value={ownerName} />
      </label>

      <label class="field-inline" for="opp-next-step">
        <span>Next step for applicants</span>
        <input id="opp-next-step" type="text" required bind:value={nextStep} />
      </label>

      <label class="field-inline" for="opp-contact">
        <span>Council contact route</span>
        <input id="opp-contact" type="text" required bind:value={contactRoute} />
      </label>

      {#if materialChangeDetected}
        <Notice tone="warning" title="Material details changed">
          <p>Saving will require re-confirmation for any confirmed referrals on this opportunity.</p>
        </Notice>
      {/if}

      <div class="action-row">
        <button type="submit" class="btn btn-primary" disabled={saving}>
          {saving ? 'Saving…' : opportunityId ? 'Save opportunity changes' : 'Save draft opportunity'}
        </button>
      </div>
    </form>

    <section aria-labelledby="m04-preview-heading">
      <h2 id="m04-preview-heading">Live public preview (P05)</h2>
      <OpportunityDetail opportunity={previewOpportunity} role="council" {onNavigate} />
    </section>
  {/if}
</section>

<style>
  .editor-form {
    display: grid;
    gap: var(--space-4);
  }
</style>
