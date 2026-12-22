<script lang="ts">
  import { api, ApiClientError, type PublicOpportunity } from '../lib/api';
  import { auth } from '../lib/auth.svelte';
  import { router, type RoutePath } from '../lib/router.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';
  import OpportunityDetail from '../components/OpportunityDetail.svelte';

  interface Props {
    opportunityId: string;
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { opportunityId, onNavigate }: Props = $props();

  let opportunity = $state<PublicOpportunity | null>(null);
  let loading = $state(true);
  let notFound = $state(false);
  let errorMessage = $state<string | null>(null);
  let interestBusy = $state(false);
  let interestSuccess = $state<string | null>(null);
  let interestError = $state<string | null>(null);

  async function loadOpportunity(id: string) {
    loading = true;
    notFound = false;
    errorMessage = null;
    interestSuccess = null;
    interestError = null;
    opportunity = null;
    try {
      opportunity = await api.opportunityDetail(id);
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 404) {
        notFound = true;
      } else {
        errorMessage =
          err instanceof ApiClientError
            ? err.message
            : 'Unable to load this opportunity right now.';
      }
    } finally {
      loading = false;
    }
  }

  function handleStartAccess(id: string) {
    router.setPendingOpportunity(id);
  }

  async function handleExpressInterest(id: string) {
    interestBusy = true;
    interestError = null;
    interestSuccess = null;
    try {
      await api.expressInterest(id);
      interestSuccess = 'Interest sent — waiting for council review.';
    } catch (err) {
      interestError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to submit your interest right now.';
    } finally {
      interestBusy = false;
    }
  }

  $effect(() => {
    void loadOpportunity(opportunityId);
  });
</script>

<section class="public-stack" aria-labelledby="opp-detail-heading">
  <header class="page-header">
    <p class="view-id">P05</p>
    <h1 id="opp-detail-heading">{opportunity ? opportunity.title : 'Opportunity details'}</h1>
    <p class="lead">Review eligibility, capacity, dates, and the next step before expressing interest.</p>
  </header>

  <div class="action-row">
    <a class="btn btn-secondary" href="/opportunities" onclick={(e) => onNavigate('/opportunities', e)}>
      Back to opportunities
    </a>
  </div>

  {#if loading}
    <LoadingSkeleton lines={5} label="Loading opportunity details…" />
  {:else if notFound}
    <Notice tone="warning" title="Opportunity not available">
      <p>
        This opportunity either does not exist or is still a draft and has not been published publicly by the council.
      </p>
    </Notice>
  {:else if errorMessage}
    <Notice tone="danger" role="alert" title="Could not load opportunity">
      <p>{errorMessage}</p>
    </Notice>
  {:else if opportunity}
    <OpportunityDetail
      {opportunity}
      role={auth.role}
      {onNavigate}
      onStartAccess={handleStartAccess}
      onExpressInterest={(id) => void handleExpressInterest(id)}
      {interestBusy}
      {interestSuccess}
      {interestError}
    />
  {/if}
</section>
