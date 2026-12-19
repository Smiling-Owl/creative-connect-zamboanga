<script lang="ts">
  import { api, ApiClientError, type PublicOpportunity } from '../lib/api';
  import { auth } from '../lib/auth.svelte';
  import { router, type RoutePath } from '../lib/router.svelte';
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

  async function loadOpportunity(id: string) {
    loading = true;
    notFound = false;
    errorMessage = null;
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
    <div class="public-card" role="status" aria-live="polite">
      <p class="muted">Loading opportunity details…</p>
    </div>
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
    />
  {/if}
</section>
