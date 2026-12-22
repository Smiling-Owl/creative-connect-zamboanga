<script lang="ts">
  import {
    api,
    ApiClientError,
    type CaseDto,
    type CouncilRecordResponse,
    type UploadDto,
  } from '../lib/api';
  import { projectRecordPreview } from '../lib/intakeDraft.svelte';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';
  import PublicProfileCard from '../components/PublicProfileCard.svelte';

  interface Props {
    recordId: string;
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { recordId, onNavigate }: Props = $props();

  let detail = $state<CouncilRecordResponse | null>(null);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let actionBusy = $state(false);
  let actionError = $state<string | null>(null);
  let actionSuccess = $state<string | null>(null);

  // Internal notes
  let internalNotes = $state('');

  // Approve options
  let approvePublicNow = $state(true);
  let approvePublicReason = $state('');

  // Request changes / decline reasons
  let changesReason = $state('');
  let declineReason = $state('');

  // Public content review (for verified records)
  let publicReviewReason = $state('');

  // Duplicate resolution
  let dupResolution = $state<'not_duplicate' | 'link_to_existing'>('not_duplicate');
  let dupTargetId = $state('');
  let dupReason = $state('');

  // Per-case resolution notes keyed by case ID
  let caseNotes = $state<Record<string, string>>({});

  // Uploaded evidence files & takedown state
  let uploads = $state<UploadDto[]>([]);
  let uploadUrls = $state<Record<string, string>>({});
  let takedownReasons = $state<Record<string, string>>({});
  let openingUploadId = $state<string | null>(null);

  // RA 10173 withdrawal anonymization
  let anonymizeConfirmed = $state(false);
  let anonymizeReason = $state('');

  const preview = $derived(detail ? projectRecordPreview(detail.record) : null);
  const hasWithdrawalCase = $derived(
    (detail?.cases ?? []).some((c) => c.kind === 'withdrawal'),
  );
  const canApprove = $derived(
    detail !== null &&
      detail.record.appState === 'under_review' &&
      !detail.record.duplicateFlag &&
      !detail.record.duplicateLinkedToId,
  );

  async function loadRecord(id: string) {
    loading = true;
    loadError = null;
    try {
      const [resp, uploadList] = await Promise.all([
        api.councilRecord(id),
        api.recordUploads(id).catch(() => [] as UploadDto[]),
      ]);
      detail = resp;
      uploads = uploadList;
      internalNotes = resp.record.internalNotes;
    } catch (err) {
      loadError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load this application for review.';
    } finally {
      loading = false;
    }
  }

  async function handleOpenUpload(uploadId: string) {
    openingUploadId = uploadId;
    actionError = null;
    try {
      const resp = await api.getUploadUrl(uploadId);
      uploadUrls = { ...uploadUrls, [uploadId]: resp.url };
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to open uploaded sample.';
    } finally {
      openingUploadId = null;
    }
  }

  async function handleTakedown(event: SubmitEvent, upload: UploadDto) {
    event.preventDefault();
    const reason = (takedownReasons[upload.id] ?? '').trim();
    if (!reason) {
      actionError = 'Enter a reason before taking down an uploaded file.';
      return;
    }
    await runAction(async () => {
      await api.takedownUpload(upload.id, reason);
      takedownReasons = { ...takedownReasons, [upload.id]: '' };
    }, `Took down "${upload.originalFilename}" and recorded the action in the audit timeline.`);
  }

  async function handleAnonymize(event: SubmitEvent) {
    event.preventDefault();
    if (!detail) return;
    if (!anonymizeConfirmed) {
      actionError = 'Check the confirmation box before permanently anonymizing this record.';
      return;
    }
    if (!anonymizeReason.trim()) {
      actionError = 'Enter a reason before anonymizing this withdrawn record.';
      return;
    }
    await runAction(async () => {
      const resp = await api.anonymizeRecord(detail!.record.id, anonymizeReason.trim());
      anonymizeConfirmed = false;
      anonymizeReason = '';
      actionSuccess = `Record anonymized (${resp.uploadsDeleted} uploads deleted, ${resp.sessionsRevoked} sessions revoked).`;
    }, 'Record permanently anonymized.');
  }

  function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }

  async function runAction(fn: () => Promise<void>, successText: string) {
    actionBusy = true;
    actionError = null;
    actionSuccess = null;
    try {
      await fn();
      actionSuccess = successText;
      await loadRecord(recordId);
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to complete that review action.';
    } finally {
      actionBusy = false;
    }
  }

  async function handleSaveNotes(event: SubmitEvent) {
    event.preventDefault();
    if (!detail) return;
    await runAction(async () => {
      await api.updateCouncilNotes(detail!.record.id, internalNotes);
    }, 'Council internal notes saved.');
  }

  async function handleStartReview() {
    if (!detail) return;
    await runAction(async () => {
      await api.startReview(detail!.record.id);
    }, 'Application moved to Under council review.');
  }

  async function handleApprove(event: SubmitEvent) {
    event.preventDefault();
    if (!detail) return;
    if (!approvePublicNow && !approvePublicReason.trim()) {
      actionError = 'Enter a reason when holding back public content approval.';
      return;
    }
    await runAction(async () => {
      await api.approveRecord(detail!.record.id, {
        approvePublicContent: approvePublicNow,
        ...(approvePublicNow ? {} : { publicChangesReason: approvePublicReason.trim() }),
      });
      approvePublicReason = '';
    }, 'Application verified.');
  }

  async function handleRequestChanges(event: SubmitEvent) {
    event.preventDefault();
    if (!detail) return;
    if (!changesReason.trim()) {
      actionError = 'Enter a reason explaining what changes are requested.';
      return;
    }
    await runAction(async () => {
      await api.requestRecordChanges(detail!.record.id, changesReason.trim());
      changesReason = '';
    }, 'Changes requested from creative.');
  }

  async function handleDecline(event: SubmitEvent) {
    event.preventDefault();
    if (!detail) return;
    if (!declineReason.trim()) {
      actionError = 'Enter a reason before declining this application.';
      return;
    }
    await runAction(async () => {
      await api.declineRecord(detail!.record.id, declineReason.trim());
      declineReason = '';
    }, 'Application declined.');
  }

  async function handlePublicReview(decision: 'approve' | 'request_changes') {
    if (!detail) return;
    if (decision === 'request_changes' && !publicReviewReason.trim()) {
      actionError = 'Enter a reason when requesting public content changes.';
      return;
    }
    await runAction(async () => {
      await api.reviewPublicContent(detail!.record.id, {
        decision,
        ...(decision === 'request_changes' ? { reason: publicReviewReason.trim() } : {}),
      });
      publicReviewReason = '';
    }, decision === 'approve' ? 'Public content approved.' : 'Public content changes requested.');
  }

  async function handleResolveDuplicate(event: SubmitEvent) {
    event.preventDefault();
    if (!detail) return;
    if (!dupReason.trim()) {
      actionError = 'Enter a reason for the duplicate resolution.';
      return;
    }
    if (dupResolution === 'link_to_existing' && !dupTargetId.trim()) {
      actionError = 'Enter the target record ID to link this duplicate record to.';
      return;
    }
    await runAction(async () => {
      await api.resolveDuplicate(detail!.record.id, {
        resolution: dupResolution,
        ...(dupResolution === 'link_to_existing' ? { targetRecordId: dupTargetId.trim() } : {}),
        reason: dupReason.trim(),
      });
      dupTargetId = '';
      dupReason = '';
    }, 'Duplicate flag resolved.');
  }

  async function handleResolveCase(
    item: CaseDto,
    outcome: 'reopen_review' | 'uphold_decline' | 'resolved',
  ) {
    const note = (caseNotes[item.id] ?? '').trim();
    if (!note) {
      actionError = 'Enter a resolution note before resolving this case.';
      return;
    }
    await runAction(async () => {
      await api.resolveCase(item.id, { outcome, resolutionNote: note });
      caseNotes = { ...caseNotes, [item.id]: '' };
    }, 'Case resolved.');
  }

  function formatTimestamp(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso;
    return parsed.toLocaleString('en-PH', {
      dateStyle: 'medium',
      timeStyle: 'short',
    });
  }

  function formatAction(action: string): string {
    return action.replace(/_/g, ' ');
  }

  $effect(() => {
    void loadRecord(recordId);
  });
</script>

<section class="public-stack" aria-labelledby="council-review-heading">
  <header class="page-header">
    <p class="view-id">M02</p>
    <h1 id="council-review-heading">
      {detail
        ? `${detail.record.councilReference ?? 'Record'} · ${detail.record.displayName}`
        : 'Application review'}
    </h1>
    <p class="lead">
      Inspect full creative details, resolve duplicate flags, record decisions, and handle open cases.
    </p>
  </header>

  <div class="action-row">
    <a class="btn btn-secondary" href="/council" onclick={(e) => onNavigate('/council', e)}>
      Back to review queue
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
      <LoadingSkeleton lines={5} label="Loading application record…" />
    </div>
  {:else if loadError}
    <Notice tone="danger" role="alert" title="Could not load record">
      <p>{loadError}</p>
    </Notice>
  {:else if detail}
    <article class="public-card">
      <div class="badge-row">
        <Badge label={detail.record.appState.replace(/_/g, ' ')} tone="info" />
        <Badge
          label={detail.record.isListed
            ? 'Listed in directory'
            : detail.record.optedIn
              ? 'Listing pending review'
              : 'Not listed (private)'}
          tone={detail.record.isListed ? 'success' : detail.record.optedIn ? 'warning' : 'neutral'}
        />
        {#if detail.record.isOverdue}
          <Badge label="Overdue (5+ days)" tone="danger" />
        {/if}
        {#if detail.record.duplicateFlag}
          <Badge label="Possible duplicate — council must resolve" tone="warning" />
        {/if}
        {#if detail.record.duplicateLinkedToId}
          <Badge label="Linked duplicate alias" tone="neutral" />
        {/if}
        {#if detail.record.updatePending}
          <Badge label="Update waiting for council review" tone="warning" />
        {/if}
        {#if detail.record.anonymizedAt}
          <Badge label="Anonymized (RA 10173)" tone="danger" />
        {/if}
      </div>

      {#if detail.record.anonymizedAt}
        <Notice tone="neutral" title="Record anonymized">
          <p>
            Personal data for this withdrawn record was scrubbed on {formatTimestamp(detail.record.anonymizedAt)}.
          </p>
        </Notice>
      {/if}

      <h2>Full application readback</h2>
      <dl class="detail-list">
        <dt>Record ID</dt>
        <dd><code>{detail.record.id}</code></dd>
        <dt>Council reference</dt>
        <dd><strong>{detail.record.councilReference ?? '—'}</strong></dd>
        <dt>Display name</dt>
        <dd>{detail.record.displayName}</dd>
        <dt>Full name (private)</dt>
        <dd>{detail.record.legalName}</dd>
        <dt>Domain &amp; sub-sector</dt>
        <dd>{detail.record.domain} · {detail.record.subsector}</dd>
        <dt>Specific practice</dt>
        <dd>{detail.record.practice}</dd>
        <dt>Skills</dt>
        <dd>{detail.record.skills.join(', ') || '—'}</dd>
        <dt>General location</dt>
        <dd>{detail.record.generalLocation}</dd>
        <dt>Interests</dt>
        <dd>{detail.record.interests.join(', ') || 'None'}</dd>
        <dt>Follow-up route (private)</dt>
        <dd>
          {detail.record.followupMode === 'coordinator_mediated'
            ? 'Coordinator-mediated'
            : detail.record.followupChannel ?? '—'}
        </dd>
        <dt>Provenance</dt>
        <dd>
          {detail.record.intakeSource}
          {detail.record.intakeSiteId ? ` · Site ${detail.record.intakeSiteId}` : ''} · Account:
          {detail.record.accountState}
        </dd>
      </dl>

      <h3>Work evidence items</h3>
      <ul class="record-list">
        {#each detail.record.evidenceItems as item (item.id)}
          <li>
            <strong>{item.label}</strong> ({item.kind}) —
            <Badge
              label={item.approvedForPublic ? 'Creative approved for public' : 'Private for review only'}
              tone={item.approvedForPublic ? 'info' : 'neutral'}
            />
            <p class="muted">{item.summary}</p>
          </li>
        {/each}
      </ul>
    </article>

    <section class="public-card panel-stack" aria-labelledby="m02-uploads-heading">
      <h2 id="m02-uploads-heading">Uploaded evidence files ({uploads.length})</h2>
      {#if uploads.length === 0}
        <EmptyState
          title="No active uploaded files attached to this record."
          body="Text work sample descriptions above remain valid for council verification."
        />
      {:else}
        <ul class="record-list">
          {#each uploads as upload (upload.id)}
            <li class="panel-stack">
              <div class="record-heading">
                <div>
                  <strong>{upload.originalFilename}</strong>
                  <p class="muted">
                    {upload.contentType} · {formatBytes(upload.sizeBytes)}
                  </p>
                </div>
                <div class="badge-row">
                  <Badge
                    label={upload.exifStripped ? 'EXIF stripped' : 'Document / no EXIF'}
                    tone={upload.exifStripped ? 'success' : 'neutral'}
                  />
                  <Badge
                    label={upload.approvedForPublic ? 'Public-approved' : 'Private'}
                    tone={upload.approvedForPublic ? 'info' : 'neutral'}
                  />
                </div>
              </div>

              <div class="action-row">
                {#if uploadUrls[upload.id]}
                  <a
                    class="btn btn-secondary"
                    href={uploadUrls[upload.id]}
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    Download / view sample
                  </a>
                {:else}
                  <button
                    type="button"
                    class="btn btn-secondary"
                    disabled={openingUploadId === upload.id}
                    onclick={() => void handleOpenUpload(upload.id)}
                  >
                    {openingUploadId === upload.id ? 'Preparing link…' : 'Open sample'}
                  </button>
                {/if}
              </div>

              <form class="decision-subpanel" novalidate onsubmit={(e) => void handleTakedown(e, upload)}>
                <label class="field-inline" for={`takedown-${upload.id}`}>
                  <span>Take down reason (required; removes file and logs audit event)</span>
                  <input
                    id={`takedown-${upload.id}`}
                    type="text"
                    required
                    placeholder="e.g., Contains personal ID document"
                    value={takedownReasons[upload.id] ?? ''}
                    oninput={(e) => {
                      takedownReasons = {
                        ...takedownReasons,
                        [upload.id]: (e.currentTarget as HTMLInputElement).value,
                      };
                    }}
                  />
                </label>
                <div class="action-row">
                  <button type="submit" class="btn btn-danger" disabled={actionBusy}>
                    Take down upload
                  </button>
                </div>
              </form>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    {#if preview}
      <section aria-labelledby="m02-preview-heading">
        <h2 id="m02-preview-heading">Public directory projection preview</h2>
        <PublicProfileCard profile={preview} showInquiryRoute={true} />
      </section>
    {/if}

    <form class="public-card panel-stack" onsubmit={handleSaveNotes}>
      <h2>Council internal notes (private)</h2>
      <p class="muted">Visible only to council administrators. Never exposed to creatives or public views.</p>
      <label class="field-inline" for="m02-internal-notes">
        <span>Internal notes</span>
        <textarea id="m02-internal-notes" bind:value={internalNotes}></textarea>
      </label>
      <div class="action-row">
        <button type="submit" class="btn btn-secondary" disabled={actionBusy}>
          Save internal notes
        </button>
      </div>
    </form>

    {#if detail.record.duplicateFlag}
      <form class="public-card panel-stack" novalidate onsubmit={handleResolveDuplicate}>
        <h2>Resolve possible duplicate</h2>
        <Notice tone="warning" title="Approval blocked until duplicate flag is resolved">
          <p>
            Confirm whether this is a distinct creative or link it as a duplicate alias of an existing record. Linking
            preserves both records and audit histories separately — records are never silently merged.
          </p>
        </Notice>

        <fieldset class="intake-fieldset">
          <legend>Resolution</legend>
          <label class="choice-row">
            <input type="radio" name="dupRes" value="not_duplicate" bind:group={dupResolution} />
            <span>Not a duplicate — clear flag</span>
          </label>
          <label class="choice-row">
            <input type="radio" name="dupRes" value="link_to_existing" bind:group={dupResolution} />
            <span>Link to existing primary record (keeps both histories separate)</span>
          </label>
        </fieldset>

        {#if dupResolution === 'link_to_existing'}
          <label class="field-inline" for="m02-dup-target">
            <span>Target primary record ID (UUID)</span>
            <input id="m02-dup-target" type="text" required bind:value={dupTargetId} />
          </label>
        {/if}

        <label class="field-inline" for="m02-dup-reason">
          <span>Reason (required)</span>
          <textarea id="m02-dup-reason" required bind:value={dupReason}></textarea>
        </label>

        <div class="action-row">
          <button type="submit" class="btn btn-primary" disabled={actionBusy}>
            Resolve duplicate flag
          </button>
        </div>
      </form>
    {/if}

    <section class="public-card panel-stack" aria-labelledby="decisions-heading">
      <h2 id="decisions-heading">Review decisions</h2>

      {#if detail.record.appState === 'received'}
        <p>Start review to claim this application for council evaluation.</p>
        <div class="action-row">
          <button
            type="button"
            class="btn btn-primary"
            disabled={actionBusy}
            onclick={() => void handleStartReview()}
          >
            Start review
          </button>
        </div>
      {:else if detail.record.appState === 'under_review'}
        <form class="decision-subpanel" novalidate onsubmit={handleApprove}>
          <h3>Approve membership</h3>
          {#if detail.record.duplicateFlag || detail.record.duplicateLinkedToId}
            <p class="muted">
              Approval is blocked while a duplicate flag is unresolved or when this record is linked as a duplicate
              alias.
            </p>
          {/if}
          <label class="check-field" for="m02-approve-public">
            <input id="m02-approve-public" type="checkbox" bind:checked={approvePublicNow} />
            <span>Approve public content at the same time (if creative opted in)</span>
          </label>
          {#if !approvePublicNow}
            <label class="field-inline" for="m02-approve-public-reason">
              <span>Reason public content needs changes (required when unchecked)</span>
              <textarea id="m02-approve-public-reason" required bind:value={approvePublicReason}></textarea>
            </label>
          {/if}
          <div class="action-row">
            <button type="submit" class="btn btn-primary" disabled={actionBusy || !canApprove}>
              Approve membership
            </button>
          </div>
        </form>

        <form class="decision-subpanel" novalidate onsubmit={handleRequestChanges}>
          <h3>Request changes</h3>
          <label class="field-inline" for="m02-changes-reason">
            <span>Reason for requesting changes (required)</span>
            <textarea id="m02-changes-reason" required bind:value={changesReason}></textarea>
          </label>
          <div class="action-row">
            <button type="submit" class="btn btn-secondary" disabled={actionBusy}>
              Request changes
            </button>
          </div>
        </form>

        <form class="decision-subpanel" novalidate onsubmit={handleDecline}>
          <h3>Decline application</h3>
          <label class="field-inline" for="m02-decline-reason">
            <span>Decline reason (required; shown to creative)</span>
            <textarea id="m02-decline-reason" required bind:value={declineReason}></textarea>
          </label>
          <div class="action-row">
            <button type="submit" class="btn btn-danger" disabled={actionBusy}>
              Decline application
            </button>
          </div>
        </form>
      {:else}
        <p class="muted">
          Current state is <strong>{detail.record.appState.replace(/_/g, ' ')}</strong>.
        </p>
      {/if}
    </section>

    {#if detail.record.appState === 'verified' && (detail.record.updatePending || detail.record.publicReviewState !== 'approved')}
      <section class="public-card panel-stack" aria-labelledby="public-review-heading">
        <h2 id="public-review-heading">Public content review</h2>
        <p class="muted">
          Current public review state: <strong>{detail.record.publicReviewState}</strong>. Approving stores the latest
          public-content fingerprint; requesting changes pauses public listing while keeping membership verified.
        </p>

        <label class="field-inline" for="m02-pub-reason">
          <span>Reason (required only when requesting public content changes)</span>
          <textarea id="m02-pub-reason" bind:value={publicReviewReason}></textarea>
        </label>

        <div class="action-row">
          <button
            type="button"
            class="btn btn-primary"
            disabled={actionBusy}
            onclick={() => void handlePublicReview('approve')}
          >
            Approve public content
          </button>
          <button
            type="button"
            class="btn btn-secondary"
            disabled={actionBusy}
            onclick={() => void handlePublicReview('request_changes')}
          >
            Request public content changes
          </button>
        </div>
      </section>
    {/if}

    <section class="public-card panel-stack" aria-labelledby="m02-cases-heading">
      <h2 id="m02-cases-heading">Cases ({detail.cases.length})</h2>
      {#if detail.cases.length === 0}
        <EmptyState
          title="No open or resolved cases on this record."
          body="Human review, correction, or withdrawal requests from the creative will appear here."
        />
      {:else}
        <ul class="record-list">
          {#each detail.cases as item (item.id)}
            <li class="panel-stack">
              <div class="record-heading">
                <strong>{formatAction(item.kind)}</strong>
                <Badge
                  label={item.state === 'open' ? 'Open' : 'Resolved'}
                  tone={item.state === 'open' ? 'warning' : 'success'}
                />
              </div>
              <p>{item.reason}</p>
              {#if item.resolutionNote}
                <p class="muted">Resolution: {item.resolutionNote}</p>
              {/if}

              {#if item.state === 'open'}
                <label class="field-inline" for={`case-note-${item.id}`}>
                  <span>Resolution note (required)</span>
                  <textarea
                    id={`case-note-${item.id}`}
                    value={caseNotes[item.id] ?? ''}
                    oninput={(e) => {
                      caseNotes = {
                        ...caseNotes,
                        [item.id]: (e.currentTarget as HTMLTextAreaElement).value,
                      };
                    }}
                  ></textarea>
                </label>

                <div class="action-row">
                  {#if item.kind === 'human_review'}
                    <button
                      type="button"
                      class="btn btn-primary"
                      disabled={actionBusy}
                      onclick={() => void handleResolveCase(item, 'reopen_review')}
                    >
                      Reopen review
                    </button>
                    <button
                      type="button"
                      class="btn btn-secondary"
                      disabled={actionBusy}
                      onclick={() => void handleResolveCase(item, 'uphold_decline')}
                    >
                      Uphold decline
                    </button>
                  {:else}
                    <button
                      type="button"
                      class="btn btn-primary"
                      disabled={actionBusy}
                      onclick={() => void handleResolveCase(item, 'resolved')}
                    >
                      Mark resolved
                    </button>
                  {/if}
                </div>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    {#if hasWithdrawalCase && !detail.record.anonymizedAt}
      <form class="public-card panel-stack danger-zone-card" novalidate onsubmit={handleAnonymize}>
        <h2>Audited RA 10173 anonymization</h2>
        <Notice tone="danger" title="Permanent PII scrubbing">
          <p>
            This record has a withdrawal request. Anonymizing permanently scrubs the creative's personal details,
            deletes all active evidence uploads, revokes active sessions, and preserves the anonymized audit log.
          </p>
        </Notice>

        <label class="field-inline" for="m02-anonymize-reason">
          <span>Reason for anonymization (required)</span>
          <textarea
            id="m02-anonymize-reason"
            required
            placeholder="e.g., Creative withdrawal request processed under RA 10173"
            bind:value={anonymizeReason}
          ></textarea>
        </label>

        <label class="check-field" for="m02-anonymize-confirm">
          <input id="m02-anonymize-confirm" type="checkbox" bind:checked={anonymizeConfirmed} />
          <span>
            <strong>Confirm:</strong> I understand this permanently scrubs PII and cannot be undone.
          </span>
        </label>

        <div class="action-row">
          <button type="submit" class="btn btn-danger" disabled={actionBusy}>
            {actionBusy ? 'Anonymizing…' : 'Permanently anonymize record'}
          </button>
        </div>
      </form>
    {/if}

    {#if detail.linkedRecords.length > 0}
      <section class="public-card panel-stack" aria-labelledby="linked-history-heading">
        <h2 id="linked-history-heading">Separately stored linked duplicate records</h2>
        <p class="muted">
          Linked records and their audit timelines are stored separately and never silently merged.
        </p>
        {#each detail.linkedRecords as linked (linked.record.id)}
          <div class="decision-subpanel">
            <div class="record-heading">
              <strong>
                {linked.record.councilReference ?? linked.record.id} · {linked.record.displayName}
              </strong>
              <a
                class="btn btn-secondary"
                href={`/council/applications/${linked.record.id}`}
                onclick={(e) => onNavigate(`/council/applications/${linked.record.id}`, e)}
              >
                Open linked record
              </a>
            </div>
            <ul class="record-list">
              {#each linked.history as ev (ev.id)}
                <li>
                  <strong>{formatAction(ev.action)}</strong> ({ev.actorRole}) · {formatTimestamp(ev.createdAt)}
                  {#if ev.reason}
                    <p class="muted">{ev.reason}</p>
                  {/if}
                </li>
              {/each}
            </ul>
          </div>
        {/each}
      </section>
    {/if}

    <section class="public-card" aria-labelledby="m02-history-heading">
      <h2 id="m02-history-heading">Audit timeline</h2>
      <ul class="record-list">
        {#each detail.history as ev (ev.id)}
          <li>
            <div class="record-heading">
              <strong>{formatAction(ev.action)}</strong>
              <span class="muted">{formatTimestamp(ev.createdAt)}</span>
            </div>
            {#if ev.fromState || ev.toState}
              <p class="muted">
                {ev.fromState ?? 'initial'} → {ev.toState ?? 'unchanged'} ({ev.actorRole})
              </p>
            {/if}
            {#if ev.reason}
              <p>{ev.reason}</p>
            {/if}
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</section>

<style>
  .panel-stack {
    display: grid;
    gap: var(--space-3);
  }

  .badge-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
  }

  .decision-subpanel {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--color-divider);
    border-radius: var(--radius-md);
    background: var(--color-surface-muted);
  }

  .decision-subpanel h3 {
    margin: 0;
  }

  .danger-zone-card {
    background: var(--tone-danger-bg);
    border-color: var(--tone-danger-ink);
  }

  .danger-zone-card h2 {
    color: var(--tone-danger-ink);
  }

  .panel-stack :global(.check-field),
  .panel-stack :global(.choice-row) {
    min-height: var(--tap-min);
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--color-divider);
    border-radius: var(--radius);
    background: var(--color-surface);
    cursor: pointer;
  }

  .panel-stack :global(.check-field input),
  .panel-stack :global(.choice-row input) {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--color-accent);
  }
</style>
