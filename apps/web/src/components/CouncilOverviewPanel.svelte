<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type CouncilOverviewResponse } from '../lib/api';
  import { formatCount, formatRatio } from '../lib/overviewText';
  import Badge from './Badge.svelte';
  import Notice from './Notice.svelte';

  let overview = $state<CouncilOverviewResponse | null>(null);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);
  let exporting = $state<'records' | 'referrals' | null>(null);
  let exportError = $state<string | null>(null);
  let exportStatus = $state<string | null>(null);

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

  onMount(() => {
    void loadOverview();
  });
</script>

<section class="overview-panel" aria-labelledby="council-overview-heading">
  <div class="overview-head">
    <div>
      <h2 id="council-overview-heading">Council overview</h2>
      {#if overview}
        <p class="synthetic-label">{overview.windowLabel}</p>
      {/if}
    </div>
    <button type="button" class="btn btn-secondary" disabled={loading} onclick={() => void loadOverview()}>
      {loading ? 'Refreshing…' : 'Refresh figures'}
    </button>
  </div>

  {#if overview}
    <p class="muted">{overview.excludesDeviceDraftsNote}</p>
  {/if}

  {#if errorMessage}
    <Notice tone="danger" role="alert" title="Could not load overview">
      <p>{errorMessage}</p>
    </Notice>
  {:else if loading && !overview}
    <div class="public-card" role="status" aria-live="polite">
      <p class="muted">Loading council overview metrics…</p>
    </div>
  {:else if overview}
    <div class="overview-grid">
      <div class="overview-block">
        <h3>Pending reviews</h3>
        <table class="overview-table">
          <caption>Current workload requiring council action</caption>
          <thead>
            <tr>
              <th scope="col">Metric</th>
              <th scope="col">Value</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">New or resubmitted</th>
              <td><span class="figure-value">{formatCount(overview.pendingReviews.newOrResubmitted)}</span></td>
            </tr>
            <tr>
              <th scope="row">Under council review</th>
              <td><span class="figure-value">{formatCount(overview.pendingReviews.underReview)}</span></td>
            </tr>
            <tr>
              <th scope="row">Pending public-content updates</th>
              <td><span class="figure-value">{formatCount(overview.pendingReviews.pendingProfileUpdates)}</span></td>
            </tr>
            <tr>
              <th scope="row">Open cases</th>
              <td><span class="figure-value">{formatCount(overview.pendingReviews.openCases)}</span></td>
            </tr>
            <tr>
              <th scope="row">Overdue (5+ days)</th>
              <td>
                <span class="figure-value">{formatCount(overview.pendingReviews.overdue)}</span>
                {#if overview.pendingReviews.overdue > 0}
                  <span class="figure-label"><Badge label="Overdue" tone="danger" /></span>
                {/if}
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="overview-block">
        <h3>Records by status</h3>
        <table class="overview-table">
          <caption>
            Non-alias creative records ({formatCount(overview.recordsByStatus.linkedAliasesExcluded)} linked duplicate
            aliases excluded)
          </caption>
          <thead>
            <tr>
              <th scope="col">Status</th>
              <th scope="col">Count</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">Total received records</th>
              <td><span class="figure-value">{formatCount(overview.recordsByStatus.total)}</span></td>
            </tr>
            <tr>
              <th scope="row">Received</th>
              <td>{formatCount(overview.recordsByStatus.received)}</td>
            </tr>
            <tr>
              <th scope="row">Under review</th>
              <td>{formatCount(overview.recordsByStatus.underReview)}</td>
            </tr>
            <tr>
              <th scope="row">Changes requested</th>
              <td>{formatCount(overview.recordsByStatus.changesRequested)}</td>
            </tr>
            <tr>
              <th scope="row">Verified member</th>
              <td>{formatCount(overview.recordsByStatus.verified)}</td>
            </tr>
            <tr>
              <th scope="row">Declined — see reason</th>
              <td>{formatCount(overview.recordsByStatus.declined)}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="overview-block">
        <h3 id="overview-funnel">Cumulative referral funnel</h3>
        <table class="overview-table">
          <caption>Cumulative stages across all referrals (base: started referrals)</caption>
          <thead>
            <tr>
              <th scope="col">Stage</th>
              <th scope="col">Share</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">Started (base)</th>
              <td><span class="figure-value">{formatCount(overview.referralFunnel.baseStarted)}</span></td>
            </tr>
            <tr>
              <th scope="row">Place offered</th>
              <td>{formatRatio(overview.referralFunnel.offered, overview.referralFunnel.baseStarted)}</td>
            </tr>
            <tr>
              <th scope="row">Offer accepted</th>
              <td>{formatRatio(overview.referralFunnel.accepted, overview.referralFunnel.baseStarted)}</td>
            </tr>
            <tr>
              <th scope="row">Place confirmed</th>
              <td>{formatRatio(overview.referralFunnel.confirmed, overview.referralFunnel.baseStarted)}</td>
            </tr>
            <tr>
              <th scope="row">Attended / completed (support received)</th>
              <td>{formatRatio(overview.referralFunnel.attended, overview.referralFunnel.baseStarted)}</td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="overview-block">
        <h3>Directory coverage &amp; opportunities</h3>
        <table class="overview-table">
          <caption>Verified listing opt-in and opportunity counts</caption>
          <thead>
            <tr>
              <th scope="col">Metric</th>
              <th scope="col">Value</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">Listed in directory</th>
              <td>
                {formatRatio(overview.directoryCoverage.listed, overview.directoryCoverage.verifiedTotal)}
              </td>
            </tr>
            <tr>
              <th scope="row">Private verified (not listed)</th>
              <td>
                {formatRatio(overview.directoryCoverage.privateVerified, overview.directoryCoverage.verifiedTotal)}
              </td>
            </tr>
            <tr>
              <th scope="row">Opportunities (total)</th>
              <td>
                {formatCount(overview.opportunities.total)}
                <span class="figure-label">
                  Draft: {formatCount(overview.opportunities.draft)} · Open: {formatCount(overview.opportunities.published)}
                  · Closed: {formatCount(overview.opportunities.closed)} · Cancelled:
                  {formatCount(overview.opportunities.cancelled)}
                </span>
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="overview-block">
        <h3>Current referrals</h3>
        <table class="overview-table">
          <caption>Current state breakdown ({formatCount(overview.referralsCurrent.total)} total)</caption>
          <thead>
            <tr>
              <th scope="col">State</th>
              <th scope="col">Count</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">Interest / under review</th>
              <td>
                {formatCount(overview.referralsCurrent.interest)} / {formatCount(overview.referralsCurrent.underReview)}
              </td>
            </tr>
            <tr>
              <th scope="row">Place offered — awaiting creative response</th>
              <td>{formatCount(overview.referralsCurrent.offered)}</td>
            </tr>
            <tr>
              <th scope="row">Accepted / Place confirmed</th>
              <td>
                {formatCount(overview.referralsCurrent.accepted)} / {formatCount(overview.referralsCurrent.confirmed)}
              </td>
            </tr>
            <tr>
              <th scope="row">Attended / Did not attend / Awaiting follow-up</th>
              <td>
                {formatCount(overview.referralsCurrent.completed)} /
                {formatCount(overview.referralsCurrent.didNotAttend)} /
                {formatCount(overview.referralsCurrent.awaitingFollowUp)}
              </td>
            </tr>
            <tr>
              <th scope="row">Offer declined by creative / Not selected / Cancelled</th>
              <td>
                {formatCount(overview.referralsCurrent.declined)} /
                {formatCount(overview.referralsCurrent.notSelected)} /
                {formatCount(overview.referralsCurrent.cancelled)}
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <div class="overview-block">
        <h3>Exceptions &amp; intake coverage</h3>
        <table class="overview-table">
          <caption>Exceptions and onboarding channel breakdown</caption>
          <thead>
            <tr>
              <th scope="col">Metric</th>
              <th scope="col">Value</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">Unresolved duplicates</th>
              <td>{formatCount(overview.exceptions.unresolvedDuplicates)}</td>
            </tr>
            <tr>
              <th scope="row">Declined records / Open cases / Cancelled referrals</th>
              <td>
                {formatCount(overview.exceptions.declinedRecords)} /
                {formatCount(overview.exceptions.openCases)} /
                {formatCount(overview.exceptions.cancelledReferrals)}
              </td>
            </tr>
            <tr>
              <th scope="row">Self-service vs. Assisted</th>
              <td>
                {formatCount(overview.coverageBySource.selfService)} self-service ·
                {formatCount(overview.coverageBySource.assisted)} assisted
              </td>
            </tr>
            {#each overview.coverageBySite as site (site.siteId)}
              <tr>
                <th scope="row">{site.siteName}</th>
                <td>{formatCount(site.recordCount)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>

    <div class="public-card export-card">
      <div>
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

  .export-card {
    display: grid;
    gap: var(--space-3);
    margin-top: var(--space-4);
  }
</style>
