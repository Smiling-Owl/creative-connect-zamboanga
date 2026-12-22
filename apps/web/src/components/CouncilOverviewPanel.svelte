<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type CouncilOverviewResponse } from '../lib/api';
  import { formatCount, formatRatio } from '../lib/overviewText';
  import Badge from './Badge.svelte';
  import LoadingSkeleton from './LoadingSkeleton.svelte';
  import Notice from './Notice.svelte';

  let overview = $state<CouncilOverviewResponse | null>(null);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);
  let exporting = $state<'records' | 'referrals' | null>(null);
  let exportError = $state<string | null>(null);
  let exportStatus = $state<string | null>(null);

  function percentWidth(numerator: number, denominator: number): string {
    if (denominator <= 0) return '0%';
    const pct = Math.max(0, Math.min(100, Math.round((numerator / denominator) * 100)));
    return `${pct}%`;
  }

  async function handleExport(kind: 'records' | 'referrals') {
    exporting = kind;
    exportError = null;
    exportStatus = null;
    const path = kind === 'records' ? api.exportRecordsUrl : api.exportReferralsUrl;
    const filename = kind === 'records' ? 'junto-records.csv' : 'junto-referrals.csv';
    try {
      const csv = await api.downloadCsv(path);
      const blob = new Blob([csv], { type: 'text/csv;charset=utf-8' });
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = filename;
      document.body.appendChild(link);
      link.click();
      link.remove();
      URL.revokeObjectURL(url);
      exportStatus = `Downloaded ${filename} (audit event recorded).`;
    } catch (err) {
      exportError =
        err instanceof ApiClientError
          ? err.message
          : 'Could not download the CSV export right now.';
    } finally {
      exporting = null;
    }
  }

  async function loadOverview() {
    loading = true;
    errorMessage = null;
    try {
      overview = await api.councilOverview();
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load council overview figures right now.';
    } finally {
      loading = false;
    }
  }

  const funnelBase = $derived(overview?.referralFunnel.baseStarted ?? 0);
  const dirTotal = $derived(overview?.directoryCoverage.verifiedTotal ?? 0);

  onMount(() => {
    void loadOverview();
  });
</script>

<section class="overview-panel" aria-labelledby="council-overview-heading">
  <div class="overview-head">
    <div class="overview-head-copy">
      <h2 id="council-overview-heading">Council overview</h2>
      {#if overview}
        <p class="synthetic-label">{overview.windowLabel}</p>
      {/if}
    </div>
    <button
      type="button"
      class="btn btn-secondary"
      disabled={loading}
      onclick={() => void loadOverview()}
    >
      {loading ? 'Refreshing…' : 'Refresh figures'}
    </button>
  </div>

  {#if overview}
    <p class="muted overview-note">{overview.excludesDeviceDraftsNote}</p>
  {/if}

  {#if errorMessage}
    <Notice tone="danger" role="alert" title="Could not load overview">
      <p>{errorMessage}</p>
    </Notice>
  {:else if loading && !overview}
    <div class="bento-card">
      <LoadingSkeleton lines={5} label="Loading council overview metrics…" />
    </div>
  {:else if overview}
    <div class="bento-grid">
      <article class="bento-card bento-card-accent bento-span-2" aria-labelledby="bento-pending-heading">
        <div class="bento-card-head">
          <div>
            <p class="bento-eyebrow">Workload</p>
            <h3 id="bento-pending-heading">Pending reviews</h3>
          </div>
          {#if overview.pendingReviews.overdue > 0}
            <Badge label="Overdue (5+ days)" tone="danger" />
          {:else}
            <Badge label="On schedule" tone="success" />
          {/if}
        </div>

        <div class="bento-hero-figures">
          <div class="bento-kpi">
            <span class="bento-figure">{formatCount(overview.pendingReviews.newOrResubmitted)}</span>
            <span class="bento-kpi-label">New or resubmitted</span>
          </div>
          <div class="bento-kpi">
            <span class="bento-figure">{formatCount(overview.pendingReviews.overdue)}</span>
            <span class="bento-kpi-label">Overdue (5+ days)</span>
          </div>
          <div class="bento-kpi">
            <span class="bento-figure">{formatCount(overview.pendingReviews.underReview)}</span>
            <span class="bento-kpi-label">Under council review</span>
          </div>
          <div class="bento-kpi">
            <span class="bento-figure">{formatCount(overview.pendingReviews.openCases)}</span>
            <span class="bento-kpi-label">Open cases</span>
          </div>
        </div>

        <p class="bento-subnote">
          Pending public-content updates: <strong>{formatCount(overview.pendingReviews.pendingProfileUpdates)}</strong>
        </p>
      </article>

      <article class="bento-card" aria-labelledby="bento-records-heading">
        <div class="bento-card-head">
          <div>
            <p class="bento-eyebrow">Registry</p>
            <h3 id="bento-records-heading">Records by status</h3>
          </div>
          <span class="bento-figure">{formatCount(overview.recordsByStatus.total)}</span>
        </div>
        <p class="bento-subnote">
          Total received records ({formatCount(overview.recordsByStatus.linkedAliasesExcluded)} linked duplicate aliases excluded)
        </p>
        <dl class="bento-kv-list">
          <div>
            <dt>Received</dt>
            <dd>{formatCount(overview.recordsByStatus.received)}</dd>
          </div>
          <div>
            <dt>Under review</dt>
            <dd>{formatCount(overview.recordsByStatus.underReview)}</dd>
          </div>
          <div>
            <dt>Changes requested</dt>
            <dd>{formatCount(overview.recordsByStatus.changesRequested)}</dd>
          </div>
          <div>
            <dt>Verified member</dt>
            <dd>{formatCount(overview.recordsByStatus.verified)}</dd>
          </div>
          <div>
            <dt>Declined — see reason</dt>
            <dd>{formatCount(overview.recordsByStatus.declined)}</dd>
          </div>
        </dl>
      </article>

      <article class="bento-card" aria-labelledby="bento-directory-heading">
        <div class="bento-card-head">
          <div>
            <p class="bento-eyebrow">Visibility &amp; offers</p>
            <h3 id="bento-directory-heading">Directory coverage &amp; opportunities</h3>
          </div>
          <span class="bento-figure">{formatCount(overview.opportunities.total)}</span>
        </div>
        <p class="bento-subnote">Total opportunities across all states</p>

        <div class="bento-split-stats">
          <div class="bento-mini-stat">
            <span class="bento-mini-value">
              {formatRatio(overview.directoryCoverage.listed, dirTotal)}
            </span>
            <span class="bento-mini-label">Listed in directory</span>
          </div>
          <div class="bento-mini-stat">
            <span class="bento-mini-value">
              {formatRatio(overview.directoryCoverage.privateVerified, dirTotal)}
            </span>
            <span class="bento-mini-label">Private verified (not listed)</span>
          </div>
        </div>

        <dl class="bento-kv-list">
          <div>
            <dt>Open (published)</dt>
            <dd>{formatCount(overview.opportunities.published)}</dd>
          </div>
          <div>
            <dt>Draft</dt>
            <dd>{formatCount(overview.opportunities.draft)}</dd>
          </div>
          <div>
            <dt>Closed / Cancelled</dt>
            <dd>{formatCount(overview.opportunities.closed)} / {formatCount(overview.opportunities.cancelled)}</dd>
          </div>
        </dl>
      </article>

      <article class="bento-card bento-span-2" aria-labelledby="overview-funnel">
        <div class="bento-card-head">
          <div>
            <p class="bento-eyebrow">Referral pipeline</p>
            <h3 id="overview-funnel">Cumulative referral funnel</h3>
          </div>
          <span class="bento-figure">{formatCount(funnelBase)}</span>
        </div>
        <p class="bento-subnote">Cumulative stages across all referrals (base: started referrals)</p>

        <div class="funnel-bars">
          {#each [
            { label: 'Started (base)', value: funnelBase },
            { label: 'Place offered', value: overview.referralFunnel.offered },
            { label: 'Offer accepted', value: overview.referralFunnel.accepted },
            { label: 'Place confirmed', value: overview.referralFunnel.confirmed },
            { label: 'Attended / completed (support received)', value: overview.referralFunnel.attended },
          ] as stage (stage.label)}
            <div class="funnel-row">
              <div class="funnel-row-head">
                <span class="funnel-stage-label">{stage.label}</span>
                <span class="funnel-stage-value">{formatRatio(stage.value, funnelBase)}</span>
              </div>
              <div class="funnel-track" aria-hidden="true">
                <div class="funnel-fill" style:width={percentWidth(stage.value, funnelBase)}></div>
              </div>
            </div>
          {/each}
        </div>
      </article>

      <article class="bento-card" aria-labelledby="bento-current-ref-heading">
        <div class="bento-card-head">
          <div>
            <p class="bento-eyebrow">Active states</p>
            <h3 id="bento-current-ref-heading">Current referrals</h3>
          </div>
          <span class="bento-figure">{formatCount(overview.referralsCurrent.total)}</span>
        </div>
        <p class="bento-subnote">Current state breakdown across all referrals</p>
        <dl class="bento-kv-list">
          <div>
            <dt>Interest / under review</dt>
            <dd>{formatCount(overview.referralsCurrent.interest)} / {formatCount(overview.referralsCurrent.underReview)}</dd>
          </div>
          <div>
            <dt>Place offered — awaiting creative response</dt>
            <dd>{formatCount(overview.referralsCurrent.offered)}</dd>
          </div>
          <div>
            <dt>Accepted / Place confirmed</dt>
            <dd>{formatCount(overview.referralsCurrent.accepted)} / {formatCount(overview.referralsCurrent.confirmed)}</dd>
          </div>
          <div>
            <dt>Attended / Did not attend / Awaiting follow-up</dt>
            <dd>
              {formatCount(overview.referralsCurrent.completed)} /
              {formatCount(overview.referralsCurrent.didNotAttend)} /
              {formatCount(overview.referralsCurrent.awaitingFollowUp)}
            </dd>
          </div>
          <div>
            <dt>Offer declined by creative / Not selected / Cancelled</dt>
            <dd>
              {formatCount(overview.referralsCurrent.declined)} /
              {formatCount(overview.referralsCurrent.notSelected)} /
              {formatCount(overview.referralsCurrent.cancelled)}
            </dd>
          </div>
        </dl>
      </article>

      <article class="bento-card" aria-labelledby="bento-exceptions-heading">
        <div class="bento-card-head">
          <div>
            <p class="bento-eyebrow">Quality &amp; channels</p>
            <h3 id="bento-exceptions-heading">Exceptions &amp; intake coverage</h3>
          </div>
          <span class="bento-figure">{formatCount(overview.exceptions.unresolvedDuplicates)}</span>
        </div>
        <p class="bento-subnote">Unresolved duplicate flags requiring council resolution</p>
        <dl class="bento-kv-list">
          <div>
            <dt>Declined / Open cases / Cancelled referrals</dt>
            <dd>
              {formatCount(overview.exceptions.declinedRecords)} /
              {formatCount(overview.exceptions.openCases)} /
              {formatCount(overview.exceptions.cancelledReferrals)}
            </dd>
          </div>
          <div>
            <dt>Self-service vs. Assisted</dt>
            <dd>
              {formatCount(overview.coverageBySource.selfService)} self-service ·
              {formatCount(overview.coverageBySource.assisted)} assisted
            </dd>
          </div>
          {#each overview.coverageBySite as site (site.siteId)}
            <div>
              <dt>{site.siteName}</dt>
              <dd>{formatCount(site.recordCount)}</dd>
            </div>
          {/each}
        </dl>
      </article>
    </div>

    <div class="bento-card export-strip">
      <div class="export-strip-copy">
        <h3>Authorized CSV exports</h3>
        <p class="muted">
          Council-only export; every download is recorded in the audit log. Internal notes are excluded.
        </p>
      </div>
      {#if exportStatus}
        <Notice tone="success" title={exportStatus} />
      {/if}
      {#if exportError}
        <Notice tone="danger" role="alert" title="Export failed">
          <p>{exportError}</p>
        </Notice>
      {/if}
      <div class="action-row">
        <button
          type="button"
          class="btn btn-secondary"
          disabled={exporting !== null}
          onclick={() => void handleExport('records')}
        >
          {exporting === 'records' ? 'Exporting records…' : 'Download records CSV'}
        </button>
        <button
          type="button"
          class="btn btn-secondary"
          disabled={exporting !== null}
          onclick={() => void handleExport('referrals')}
        >
          {exporting === 'referrals' ? 'Exporting referrals…' : 'Download referrals CSV'}
        </button>
      </div>
    </div>
  {/if}
</section>

<style>
  .overview-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .overview-head-copy {
    display: grid;
    gap: var(--space-2);
  }

  .overview-head-copy h2 {
    margin: 0;
  }

  .overview-note {
    margin: var(--space-3) 0 0;
  }

  .bento-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-4);
    margin-top: var(--space-5);
  }

  .bento-card {
    min-width: 0;
    display: grid;
    gap: var(--space-3);
    padding: var(--space-5);
    border: 1px solid var(--color-divider);
    border-radius: var(--radius-lg);
    background: var(--color-surface);
    box-shadow: var(--shadow-card);
  }

  .bento-card-accent {
    background: var(--tint-yellow);
    border-color: var(--color-border-soft);
    box-shadow: var(--shadow-raised);
  }

  .bento-card-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .bento-card-head h3 {
    margin: 0;
  }

  .bento-eyebrow {
    margin: 0 0 var(--space-1);
    font-size: var(--text-eyebrow);
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--color-ink-muted);
  }

  .bento-figure {
    font-size: var(--text-figure);
    font-weight: 800;
    line-height: 1;
    letter-spacing: var(--tracking-heading);
    color: var(--color-ink);
    font-variant-numeric: tabular-nums;
  }

  .bento-subnote {
    margin: 0;
    font-size: var(--text-sm);
    color: var(--color-ink-muted);
  }

  .bento-hero-figures {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3);
    padding-top: var(--space-2);
  }

  .bento-kpi {
    min-width: 0;
    display: grid;
    gap: var(--space-1);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    border: 1px solid var(--color-divider);
  }

  .bento-kpi-label {
    font-size: var(--text-sm);
    color: var(--color-ink-muted);
    overflow-wrap: anywhere;
  }

  .bento-split-stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr));
    gap: var(--space-3);
  }

  .bento-mini-stat {
    min-width: 0;
    display: grid;
    gap: var(--space-1);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--color-surface-muted);
  }

  .bento-mini-value {
    font-size: var(--text-lg);
    font-weight: 800;
    color: var(--color-ink);
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }

  .bento-mini-label {
    font-size: var(--text-sm);
    color: var(--color-ink-muted);
  }

  .bento-kv-list {
    margin: 0;
    display: grid;
    gap: 0;
    font-variant-numeric: tabular-nums;
  }

  .bento-kv-list > div {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-2);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--color-divider);
  }

  .bento-kv-list > div:last-child {
    border-bottom: 0;
    padding-bottom: 0;
  }

  .bento-kv-list dt {
    color: var(--color-ink-muted);
    font-size: var(--text-sm);
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .bento-kv-list dd {
    margin: 0;
    font-weight: 700;
    color: var(--color-ink);
  }

  .funnel-bars {
    display: grid;
    gap: var(--space-3);
  }

  .funnel-row {
    display: grid;
    gap: var(--space-1);
  }

  .funnel-row-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }

  .funnel-stage-label {
    font-weight: 600;
    color: var(--color-ink);
  }

  .funnel-stage-value {
    font-weight: 700;
    color: var(--color-ink-muted);
    font-variant-numeric: tabular-nums;
  }

  .funnel-track {
    height: 10px;
    border-radius: 999px;
    background: var(--color-track);
    overflow: hidden;
  }

  .funnel-fill {
    height: 100%;
    border-radius: 999px;
    background: var(--color-accent);
  }

  .export-strip {
    margin-top: var(--space-4);
  }

  .export-strip-copy h3 {
    margin: 0 0 var(--space-1);
  }

  .export-strip-copy p {
    margin: 0;
  }

  @media (min-width: 768px) {
    .bento-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .bento-span-2 {
      grid-column: 1 / -1;
    }

    .bento-hero-figures {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }

  @media (max-width: 479px) {
    .bento-card {
      padding: var(--space-4);
    }

    .bento-hero-figures {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
