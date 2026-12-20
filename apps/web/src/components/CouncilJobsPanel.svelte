<script lang="ts">
  import { onMount } from 'svelte';
  import { api, ApiClientError, type JobSummaryDto } from '../lib/api';
  import Badge, { type BadgeTone } from './Badge.svelte';
  import Notice from './Notice.svelte';

  let jobs = $state<JobSummaryDto[]>([]);
  let loading = $state(true);
  let errorMessage = $state<string | null>(null);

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
    <button type="button" class="btn btn-secondary" disabled={loading} onclick={() => void loadJobs()}>
      {loading ? 'Refreshing…' : 'Refresh jobs'}
    </button>
  </div>

  <div class="jobs-counts">
    <Badge label={`Queued: ${queuedCount}`} tone={queuedCount > 0 ? 'warning' : 'neutral'} />
    <Badge label={`Succeeded: ${succeededCount}`} tone="success" />
    <Badge label={`Dead-letter: ${deadLetterCount}`} tone={deadLetterCount > 0 ? 'danger' : 'neutral'} />
  </div>

  {#if errorMessage}
    <Notice tone="warning" title="Could not load jobs">
      <p>{errorMessage}</p>
    </Notice>
  {:else if loading && jobs.length === 0}
    <p class="muted" role="status" aria-live="polite">Loading outbound jobs…</p>
  {:else if latestJobs.length === 0}
    <p class="muted">No outbound notification jobs queued yet.</p>
  {:else}
    <ul class="record-list">
      {#each latestJobs as { job, tone } (job.id)}
        <li>
          <div class="job-row-head">
            <strong>#{job.id} · {formatKind(job.kind)}</strong>
            <Badge label={job.state.replace(/_/g, ' ')} {tone} />
          </div>
          <p class="muted">
            Attempts: {job.attempts}/{job.maxAttempts} · Created: {formatTimestamp(job.createdAt)}
            {#if job.completedAt}
              · Completed: {formatTimestamp(job.completedAt)}
            {/if}
          </p>
          {#if job.lastError}
            <p class="muted">Last error: {job.lastError}</p>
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

  .jobs-counts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
