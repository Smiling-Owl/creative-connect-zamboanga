<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type JobSummaryDto } from '../lib/api';
  import Badge, { type BadgeTone } from './Badge.svelte';
  import EmptyState from './EmptyState.svelte';
  import LoadingSkeleton from './LoadingSkeleton.svelte';
  import Notice from './Notice.svelte';

  let jobs = $state<JobSummaryDto[]>([]);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);
  let retryingId = $state<number | null>(null);
  let retrySuccess = $state<string | null>(null);
  let retryError = $state<string | null>(null);

  function jobTone(state: string): BadgeTone {
    switch (state) {
      case 'succeeded':
        return 'success';
      case 'running':
        return 'info';
      case 'queued':
        return 'warning';
      case 'dead_letter':
        return 'danger';
      default:
        return 'neutral';
    }
  }

  function formatKind(kind: string): string {
    return kind.replace(/_/g, ' ');
  }

  function formatTimestamp(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso;
    return parsed.toLocaleString('en-PH', {
      dateStyle: 'medium',
      timeStyle: 'short',
    });
  }

  const queuedCount = $derived(
    jobs.filter((j) => j.state === 'queued' || j.state === 'running').length,
  );
  const succeededCount = $derived(jobs.filter((j) => j.state === 'succeeded').length);
  const deadLetterCount = $derived(jobs.filter((j) => j.state === 'dead_letter').length);
  const latestJobs = $derived(
    jobs.slice(0, 5).map((job) => ({
      job,
      tone: jobTone(job.state),
    })),
  );

  async function loadJobs() {
    loading = true;
    errorMessage = null;
    try {
      jobs = await api.councilJobs();
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load outbound notification jobs right now.';
    } finally {
      loading = false;
    }
  }

  async function handleRetry(job: JobSummaryDto) {
    retryingId = job.id;
    retrySuccess = null;
    retryError = null;
    try {
      await api.retryCouncilJob(job.id);
      retrySuccess = `Re-queued job #${job.id} (${formatKind(job.kind)}).`;
      await loadJobs();
    } catch (err) {
      retryError =
        err instanceof ApiClientError ? err.message : 'Unable to retry that job right now.';
    } finally {
      retryingId = null;
    }
  }

  onMount(() => {
    void loadJobs();
  });
</script>

<section class="public-card jobs-panel" aria-labelledby="council-jobs-heading">
  <div class="jobs-head">
    <div>
      <h2 id="council-jobs-heading">Outbound notification jobs</h2>
      <p class="muted">
        Background delivery queue status (summary metadata only — no recipient PII displayed).
      </p>
    </div>
    <button
      type="button"
      class="btn btn-secondary"
      disabled={loading}
      onclick={() => void loadJobs()}
    >
      {loading ? 'Refreshing…' : 'Refresh jobs'}
    </button>
  </div>

  <div class="jobs-counts" role="group" aria-label="Job queue summary counts">
    <span class="job-pill" data-tone={queuedCount > 0 ? 'warning' : 'neutral'}>
      Queued: <strong>{queuedCount}</strong>
    </span>
    <span class="job-pill" data-tone="success">
      Succeeded: <strong>{succeededCount}</strong>
    </span>
    <span class="job-pill" data-tone={deadLetterCount > 0 ? 'danger' : 'neutral'}>
      Dead-letter: <strong>{deadLetterCount}</strong>
    </span>
  </div>

  {#if retrySuccess}
    <Notice tone="success" title={retrySuccess} />
  {/if}
  {#if retryError}
    <Notice tone="danger" role="alert" title="Could not retry job">
      <p>{retryError}</p>
    </Notice>
  {/if}

  {#if errorMessage}
    <Notice tone="warning" title="Could not load jobs">
      <p>{errorMessage}</p>
    </Notice>
  {:else if loading && jobs.length === 0}
    <LoadingSkeleton lines={3} label="Loading outbound jobs…" />
  {:else if latestJobs.length === 0}
    <EmptyState
      title="No outbound notification jobs queued yet."
      body="Simulated delivery jobs appear here when the council issues referrals, updates, or staff invites."
    />
  {:else}
    <ul class="record-list job-list">
      {#each latestJobs as { job, tone } (job.id)}
        <li class="job-row">
          <div class="job-row-head">
            <strong>#{job.id} · {formatKind(job.kind)}</strong>
            <Badge label={job.state.replace(/_/g, ' ')} {tone} />
          </div>
          <p class="muted job-meta">
            Attempts: {job.attempts}/{job.maxAttempts} · Created: {formatTimestamp(job.createdAt)}
            {#if job.completedAt}
              · Completed: {formatTimestamp(job.completedAt)}
            {/if}
          </p>
          {#if job.lastError}
            <p class="job-error">Last error: {job.lastError}</p>
          {/if}
          {#if job.state === 'dead_letter'}
            <div class="action-row">
              <button
                type="button"
                class="btn btn-secondary"
                disabled={retryingId === job.id}
                onclick={() => void handleRetry(job)}
              >
                {retryingId === job.id ? 'Retrying…' : 'Retry job'}
              </button>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .jobs-panel {
    display: grid;
    gap: var(--space-3);
  }

  .jobs-head,
  .job-row-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .jobs-head h2 {
    margin: 0 0 var(--space-1);
  }

  .jobs-head p {
    margin: 0;
  }

  .jobs-counts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-md);
    background: var(--color-surface-muted);
  }

  .job-pill {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding: var(--space-1) var(--space-3);
    border-radius: 999px;
    font-size: var(--text-sm);
    font-variant-numeric: tabular-nums;
    background: var(--tone-neutral-bg);
    color: var(--tone-neutral-ink);
  }

  .job-pill[data-tone='success'] {
    background: var(--tone-success-bg);
    color: var(--tone-success-ink);
  }

  .job-pill[data-tone='warning'] {
    background: var(--tone-warning-bg);
    color: var(--tone-warning-ink);
  }

  .job-pill[data-tone='danger'] {
    background: var(--tone-danger-bg);
    color: var(--tone-danger-ink);
  }

  .job-row {
    display: grid;
    gap: var(--space-1);
  }

  .job-meta {
    margin: 0;
    font-size: var(--text-sm);
    font-variant-numeric: tabular-nums;
  }

  .job-error {
    margin: 0;
    font-size: var(--text-sm);
    color: var(--tone-danger-ink);
  }
</style>
