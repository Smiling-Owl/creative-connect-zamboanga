<script lang="ts">
  import type { PublicOpportunity, UserRole } from '../lib/api';
  import { defaultRouteForRole, type RoutePath } from '../lib/router.svelte';
  import Badge, { type BadgeTone } from './Badge.svelte';
  import Notice from './Notice.svelte';

  interface Props {
    opportunity: PublicOpportunity;
    role: UserRole;
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
    onStartAccess?: (opportunityId: string) => void;
    onExpressInterest?: (opportunityId: string) => void;
    interestBusy?: boolean;
    interestSuccess?: string | null;
    interestError?: string | null;
  }

  let {
    opportunity,
    role,
    onNavigate,
    onStartAccess,
    onExpressInterest,
    interestBusy = false,
    interestSuccess = null,
    interestError = null,
  }: Props = $props();

  function statusMeta(state: string): { label: string; tone: BadgeTone } {
    switch (state) {
      case 'published':
        return { label: 'Open (published)', tone: 'success' };
      case 'closed':
        return { label: 'Closed', tone: 'neutral' };
      case 'cancelled':
        return { label: 'Cancelled', tone: 'danger' };
      default:
        return { label: 'Draft', tone: 'neutral' };
    }
  }

  const status = $derived(statusMeta(opportunity.state));
  const isOpen = $derived(opportunity.state === 'published');
  const workspacePath = $derived(defaultRouteForRole(role));

  function handleGuestAccess(event: MouseEvent) {
    event.preventDefault();
    onStartAccess?.(opportunity.id);
    onNavigate('/access');
  }
</script>

<article class="public-card opp-detail" aria-labelledby={`opp-${opportunity.id}`}>
  <div class="opp-head">
    <div>
      <h2 id={`opp-${opportunity.id}`}>{opportunity.title}</h2>
      <p class="muted">{opportunity.providerName} · {opportunity.kind}</p>
    </div>
    <Badge label={status.label} tone={status.tone} />
  </div>

  <p>{opportunity.description}</p>

  <dl class="detail-list">
    <dt>Provider</dt>
    <dd>{opportunity.providerName}</dd>

    <dt>Eligibility</dt>
    <dd>{opportunity.eligibility}</dd>

    <dt>Cost</dt>
    <dd>{opportunity.cost}</dd>

    <dt>Capacity</dt>
    <dd>{opportunity.capacity} {opportunity.capacity === 1 ? 'slot' : 'slots'}</dd>

    <dt>Deadline</dt>
    <dd>{opportunity.deadlineDate}</dd>

    <dt>Location / mode</dt>
    <dd>{opportunity.deliveryLocation}</dd>

    <dt>Next step</dt>
    <dd>{opportunity.nextStep}</dd>

    <dt>Council contact route</dt>
    <dd>{opportunity.contactRoute}</dd>
  </dl>

  {#if !isOpen}
    <Notice tone={opportunity.state === 'cancelled' ? 'danger' : 'neutral'} title="Not accepting new interest">
      <p>
        This opportunity is currently <strong>{status.label.toLowerCase()}</strong>. You can still review its details or
        browse other open opportunities.
      </p>
    </Notice>
  {:else if role === 'guest'}
    <div class="opp-action-panel">
      <h3>Ready to express interest?</h3>
      <p class="muted">
        Sign in, create a creative account, or claim an assisted record. We will keep this opportunity handy so you can
        return right after signing in.
      </p>
      <div class="action-row">
        <a class="btn btn-primary" href="/access" onclick={handleGuestAccess}>
          Sign in or register for this opportunity
        </a>
        <a class="btn btn-secondary" href="/guidance" onclick={(e) => onNavigate('/guidance', e)}>
          Ask about assisted registration
        </a>
      </div>
    </div>
  {:else if role === 'creative'}
    <div class="opp-action-panel">
      <h3>Express interest</h3>
      {#if interestSuccess}
        <Notice tone="success" title={interestSuccess}>
          <div class="action-row">
            <a class="btn btn-secondary" href="/me/referrals" onclick={(e) => onNavigate('/me/referrals', e)}>
              View my referrals
            </a>
          </div>
        </Notice>
      {:else}
        {#if interestError}
          <Notice tone="danger" role="alert" title="Could not express interest">
            <p>{interestError}</p>
          </Notice>
        {/if}
        <p class="muted">
          Verified creative accounts can express interest in published opportunities. The council reviews all interest
          before offering and confirming places within capacity.
        </p>
        <div class="action-row">
          {#if onExpressInterest}
            <button
              type="button"
              class="btn btn-primary"
              disabled={interestBusy}
              onclick={() => onExpressInterest?.(opportunity.id)}
            >
              {interestBusy ? 'Sending interest…' : 'Express interest'}
            </button>
          {/if}
          <a class="btn btn-secondary" href="/me/referrals" onclick={(e) => onNavigate('/me/referrals', e)}>
            My referrals
          </a>
        </div>
      {/if}
    </div>
  {:else}
    <Notice tone="neutral" title="Viewing public opportunity details">
      <p>
        Expressing interest is available for creative accounts. Manage referrals or assist creatives from your
        workspace.
      </p>
      <div class="action-row">
        <a class="btn btn-secondary" href={workspacePath} onclick={(e) => onNavigate(workspacePath, e)}>
          Return to workspace
        </a>
      </div>
    </Notice>
  {/if}
</article>

<style>
  .opp-detail {
    display: grid;
    gap: var(--space-4);
  }

  .opp-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .opp-head h2 {
    margin-bottom: var(--space-1);
  }

  .opp-head p {
    margin: 0;
  }

  .opp-action-panel {
    border-top: 1px solid var(--color-divider);
    padding-top: var(--space-4);
  }

  .opp-action-panel h3 {
    margin-bottom: var(--space-2);
  }
</style>
