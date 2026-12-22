<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    api,
    ApiClientError,
    type CreativeRecordDetail,
    type DomainTaxonomyEntry,
    type EvidenceItem,
    type FollowupMode,
  } from '../lib/api';
  import {
    createEmptyEvidence,
    parseCommaList,
    projectRecordPreview,
  } from '../lib/intakeDraft.svelte';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';
  import PublicProfileCard from '../components/PublicProfileCard.svelte';

  interface Props {
    taxonomy: DomainTaxonomyEntry[];
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { taxonomy, onNavigate }: Props = $props();

  let record = $state<CreativeRecordDetail | null>(null);
  let loading = $state(true);
  let loadError = $state<string | null>(null);

  // Editable profile fields
  let displayName = $state('');
  let legalName = $state('');
  let domain = $state('');
  let subsector = $state('');
  let practice = $state('');
  let skillsText = $state('');
  let generalLocation = $state('');
  let interestsText = $state('');
  let followupMode = $state<FollowupMode>('own_channel');
  let followupChannel = $state('');
  let evidenceItems = $state<EvidenceItem[]>([]);
  let nextEvidenceId = $state(2);

  // Save / visibility / withdrawal state
  let saving = $state(false);
  let saveError = $state<string | null>(null);
  let saveStatus = $state<string | null>(null);
  let visibilitySaving = $state(false);
  let withdrawalReason = $state('');
  let withdrawalSubmitting = $state(false);
  let withdrawalError = $state<string | null>(null);
  let withdrawalSuccess = $state<string | null>(null);
  let exportingData = $state(false);
  let exportDataError = $state<string | null>(null);
  let exportDataSuccess = $state<string | null>(null);
  let errorEl = $state<HTMLDivElement | null>(null);

  async function handleExportMyData() {
    exportingData = true;
    exportDataError = null;
    exportDataSuccess = null;
    try {
      const data = await api.exportMyData();
      const blob = new Blob([JSON.stringify(data, null, 2)], {
        type: 'application/json;charset=utf-8',
      });
      const url = URL.createObjectURL(blob);
      const link = document.createElement('a');
      link.href = url;
      link.download = 'junto-my-data.json';
      document.body.appendChild(link);
      link.click();
      link.remove();
      URL.revokeObjectURL(url);
      exportDataSuccess = 'Downloaded junto-my-data.json (RA 10173 data export logged).';
    } catch (err) {
      exportDataError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to download your data export right now.';
    } finally {
      exportingData = false;
    }
  }

  let uploadingFile = $state(false);
  let uploadApprovedForPublic = $state(false);
  let uploadError = $state<string | null>(null);
  let uploadStatus = $state<string | null>(null);

  const MAX_UPLOAD_BYTES = 5 * 1024 * 1024;

  async function handleFileUpload(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;

    uploadError = null;
    uploadStatus = null;

    if (file.size > MAX_UPLOAD_BYTES) {
      uploadError = 'File exceeds the 5 MB limit. Choose a smaller JPEG, PNG, WebP, or PDF file.';
      input.value = '';
      return;
    }

    uploadingFile = true;
    try {
      const uploaded = await api.uploadEvidence(file, {
        creativeRecordId: record?.id,
        approvedForPublic: uploadApprovedForPublic,
      });
      const newItem: EvidenceItem = {
        id: uploaded.id,
        kind: 'sample',
        label: uploaded.originalFilename,
        summary: `Uploaded sample (${uploaded.contentType}${uploaded.exifStripped ? ', EXIF stripped' : ''})`,
        approvedForPublic: uploaded.approvedForPublic,
      };
      evidenceItems = [...evidenceItems, newItem];
      uploadStatus = `Uploaded "${uploaded.originalFilename}"${uploaded.exifStripped ? ' (EXIF metadata stripped)' : ''}. Save profile changes to attach it.`;
    } catch (err) {
      uploadError =
        err instanceof ApiClientError
          ? err.message
          : 'Could not upload the file right now. Text descriptions still work without a file.';
    } finally {
      uploadingFile = false;
      input.value = '';
    }
  }

  const subsectors = $derived(
    taxonomy.find((entry) => entry.domain === domain)?.subsectors ?? [],
  );

  const preview = $derived(record ? projectRecordPreview(record) : null);

  function hydrateForm(rec: CreativeRecordDetail) {
    displayName = rec.displayName;
    legalName = rec.legalName;
    domain = rec.domain;
    subsector = rec.subsector;
    practice = rec.practice;
    skillsText = rec.skills.join(', ');
    generalLocation = rec.generalLocation;
    interestsText = rec.interests.join(', ');
    followupMode = rec.followupMode;
    followupChannel = rec.followupChannel ?? '';
    evidenceItems =
      rec.evidenceItems.length > 0
        ? rec.evidenceItems.map((item) => ({ ...item }))
        : [createEmptyEvidence(1)];
    nextEvidenceId = evidenceItems.length + 1;
  }

  async function loadRecord() {
    loading = true;
    loadError = null;
    try {
      const home = await api.myRecord();
      record = home.record;
      if (home.record) {
        hydrateForm(home.record);
      }
    } catch (err) {
      loadError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load your profile right now.';
    } finally {
      loading = false;
    }
  }

  function handleDomainChange() {
    if (!subsectors.includes(subsector)) {
      subsector = '';
    }
  }

  function addEvidence() {
    evidenceItems = [...evidenceItems, createEmptyEvidence(nextEvidenceId++)];
  }

  function removeEvidence(id: string) {
    if (evidenceItems.length <= 1) return;
    evidenceItems = evidenceItems.filter((item) => item.id !== id);
  }

  async function toggleVisibility() {
    if (!record) return;
    visibilitySaving = true;
    saveError = null;
    saveStatus = null;
    try {
      const updated = await api.setVisibility(record.id, !record.optedIn);
      record = updated;
      saveStatus = updated.optedIn
        ? 'Public listing opt-in enabled.'
        : 'Public listing turned off immediately. Your record remains eligible for council referrals.';
    } catch (err) {
      saveError =
        err instanceof ApiClientError
          ? err.message
          : 'Could not update your public visibility setting.';
    } finally {
      visibilitySaving = false;
    }
  }

  async function handleSaveProfile(event: SubmitEvent) {
    event.preventDefault();
    if (!record) return;
    saveError = null;
    saveStatus = null;

    const skills = parseCommaList(skillsText);
    const cleanedEvidence = evidenceItems
      .filter((item) => item.label.trim().length > 0 && item.summary.trim().length > 0)
      .map((item) => ({
        id: item.id,
        kind: item.kind,
        label: item.label.trim(),
        summary: item.summary.trim(),
        approvedForPublic: item.approvedForPublic,
      }));

    if (
      !displayName.trim() ||
      !legalName.trim() ||
      !domain.trim() ||
      !subsector.trim() ||
      !practice.trim() ||
      !generalLocation.trim() ||
      skills.length === 0 ||
      cleanedEvidence.length === 0 ||
      (followupMode === 'own_channel' && !followupChannel.trim())
    ) {
      saveError =
        'Please complete all required fields (display name, private full name, domain, sub-sector, practice, general location, at least one skill, follow-up channel, and at least one work sample).';
      await tick();
      errorEl?.focus();
      return;
    }

    saving = true;
    try {
      const updated = await api.updateRecord(record.id, {
        baseVersion: record.version,
        displayName: displayName.trim(),
        legalName: legalName.trim(),
        domain: domain.trim(),
        subsector: subsector.trim(),
        practice: practice.trim(),
        skills,
        generalLocation: generalLocation.trim(),
        interests: parseCommaList(interestsText),
        followupMode,
        followupChannel: followupMode === 'own_channel' ? followupChannel.trim() : null,
        evidenceItems: cleanedEvidence,
        acknowledgedInfoUse: record.acknowledgedInfoUse,
      });
      record = updated;
      hydrateForm(updated);
      saveStatus = updated.updatePending
        ? 'Profile saved. Because public-facing fields changed, your public listing is paused until the council reviews the update (your verified status stays active).'
        : 'Profile saved.';
    } catch (err) {
      saveError =
        err instanceof ApiClientError
          ? err.message
          : 'Could not save your profile changes right now.';
      await tick();
      errorEl?.focus();
    } finally {
      saving = false;
    }
  }

  async function handleWithdrawal(event: SubmitEvent) {
    event.preventDefault();
    if (!record) return;
    withdrawalError = null;
    withdrawalSuccess = null;

    if (!withdrawalReason.trim()) {
      withdrawalError = 'Enter a short reason for your withdrawal request.';
      return;
    }

    withdrawalSubmitting = true;
    try {
      await api.createCase(record.id, {
        kind: 'withdrawal',
        reason: withdrawalReason.trim(),
      });
      withdrawalReason = '';
      withdrawalSuccess =
        'Withdrawal request submitted. Your public listing has been turned off immediately.';
      await loadRecord();
    } catch (err) {
      withdrawalError =
        err instanceof ApiClientError
          ? err.message
          : 'Could not submit your withdrawal request right now.';
    } finally {
      withdrawalSubmitting = false;
    }
  }

  onMount(() => {
    void loadRecord();
  });
</script>

<section class="public-stack" aria-labelledby="profile-settings-heading">
  <header class="page-header">
    <p class="view-id">C02</p>
    <h1 id="profile-settings-heading">Profile &amp; privacy</h1>
    <p class="lead">
      Update your creative profile, control public directory visibility, and preview what appears publicly.
    </p>
  </header>

  <div class="action-row">
    <a class="btn btn-secondary" href="/me" onclick={(e) => onNavigate('/me', e)}>Back to my home</a>
  </div>

  {#if loading}
    <div class="public-card">
      <LoadingSkeleton lines={5} label="Loading your profile settings…" />
    </div>
  {:else if loadError}
    <Notice tone="danger" role="alert" title="Could not load profile">
      <p>{loadError}</p>
    </Notice>
  {:else if !record}
    <EmptyState
      title="No creative record yet"
      body="Submit a creative intake application first to manage your profile and privacy settings."
      actionLabel="Start creative intake"
      onAction={() => onNavigate('/apply')}
    />
  {:else}
    {#if saveStatus}
      <Notice tone="success" title={saveStatus} />
    {/if}

    <article class="public-card visibility-card">
      <div class="vis-head">
        <div>
          <h2>Public directory visibility</h2>
          <p class="muted">
            Turning off public listing hides your profile from the public directory immediately. It does
            <strong>not</strong> affect your verification status or council opportunity referrals.
          </p>
        </div>
        <Badge
          label={record.isListed
            ? 'Listed in directory'
            : record.optedIn
              ? 'Listing pending review'
              : 'Not listed (private)'}
          tone={record.isListed ? 'success' : record.optedIn ? 'warning' : 'neutral'}
        />
      </div>

      <div class="action-row">
        <button
          type="button"
          class="btn btn-secondary"
          disabled={visibilitySaving}
          onclick={() => void toggleVisibility()}
        >
          {visibilitySaving
            ? 'Updating…'
            : record.optedIn
              ? 'Turn off public listing (make private)'
              : 'Opt in to public directory listing'}
        </button>
      </div>
    </article>

    {#if preview}
      <section aria-labelledby="c02-preview-heading">
        <h2 id="c02-preview-heading">Current public profile preview</h2>
        <PublicProfileCard profile={preview} showInquiryRoute={true} />
      </section>
    {/if}

    <form class="public-card profile-form" novalidate onsubmit={handleSaveProfile}>
      <h2>Edit profile details</h2>
      <p class="muted">
        Changes to private contact details or interests do not hide your public listing. Changes to your display name,
        domain, sub-sector, practice, skills, location, or public work samples trigger a council public-content
        re-review while keeping your verified status active.
      </p>

      {#if saveError}
        <div class="notice notice-danger" role="alert" tabindex="-1" bind:this={errorEl}>
          <p class="notice-title">Please check your profile details</p>
          <p>{saveError}</p>
        </div>
      {/if}

      <label class="field-inline" for="c02-display-name">
        <span>Display name (triggers public re-review if changed)</span>
        <input id="c02-display-name" type="text" required bind:value={displayName} />
      </label>

      <label class="field-inline" for="c02-legal-name">
        <span>Full name for council record (private)</span>
        <input id="c02-legal-name" type="text" required bind:value={legalName} />
      </label>

      <label class="field-inline" for="c02-domain">
        <span>Creative domain (triggers public re-review if changed)</span>
        <select id="c02-domain" required bind:value={domain} onchange={handleDomainChange}>
          <option value="">Select a domain</option>
          {#each taxonomy as entry (entry.domain)}
            <option value={entry.domain}>{entry.domain}</option>
          {/each}
        </select>
      </label>

      <label class="field-inline" for="c02-subsector">
        <span>Creative sub-sector (triggers public re-review if changed)</span>
        <select id="c02-subsector" required disabled={!domain} bind:value={subsector}>
          <option value="">Select a sub-sector</option>
          {#each subsectors as sub (sub)}
            <option value={sub}>{sub}</option>
          {/each}
        </select>
      </label>

      <label class="field-inline" for="c02-practice">
        <span>Specific creative practice (triggers public re-review if changed)</span>
        <input id="c02-practice" type="text" required bind:value={practice} />
      </label>

      <label class="field-inline" for="c02-skills">
        <span>Skills (comma-separated; triggers public re-review if changed)</span>
        <input id="c02-skills" type="text" required bind:value={skillsText} />
      </label>

      <label class="field-inline" for="c02-location">
        <span>General location (barangay or district; do not enter a street address)</span>
        <input id="c02-location" type="text" required bind:value={generalLocation} />
      </label>

      <label class="field-inline" for="c02-interests">
        <span>Support or opportunity interests (private, comma-separated)</span>
        <input id="c02-interests" type="text" bind:value={interestsText} />
      </label>

      {#if followupMode === 'own_channel'}
        <label class="field-inline" for="c02-followup">
          <span>Follow-up contact channel (private)</span>
          <input id="c02-followup" type="text" required bind:value={followupChannel} />
        </label>
      {/if}

      <div class="upload-box">
        <label class="field-inline" for="c02-file-upload">
          <span>Upload optional work sample file (JPEG, PNG, WebP, or PDF)</span>
          <span id="c02-file-upload-hint" class="field-hint">
            Optional — max 5 MB; JPEG/PNG/WebP EXIF metadata is stripped automatically; text descriptions remain valid
            with no file required.
          </span>
          <input
            id="c02-file-upload"
            type="file"
            accept="image/jpeg,image/png,image/webp,application/pdf"
            disabled={uploadingFile}
            aria-describedby="c02-file-upload-hint"
            onchange={(e) => void handleFileUpload(e)}
          />
        </label>
        <label class="check-field" for="c02-upload-public">
          <input
            id="c02-upload-public"
            type="checkbox"
            bind:checked={uploadApprovedForPublic}
          />
          <span>Allow uploaded file on my public directory profile</span>
        </label>
        {#if uploadingFile}
          <p class="muted" role="status" aria-live="polite">Uploading and stripping image metadata…</p>
        {/if}
        {#if uploadStatus}
          <p class="upload-status" role="status" aria-live="polite">{uploadStatus}</p>
        {/if}
        {#if uploadError}
          <p class="field-error" role="alert">{uploadError}</p>
        {/if}
      </div>

      {#each evidenceItems as item, idx (item.id)}
        <fieldset class="evidence-group">
          <div class="vis-head">
            <legend>Work sample {idx + 1}</legend>
            {#if evidenceItems.length > 1}
              <button type="button" class="btn btn-secondary" onclick={() => removeEvidence(item.id)}>
                Remove
              </button>
            {/if}
          </div>
          <label class="field-inline" for={`c02-ev-kind-${idx}`}>
            <span>Evidence type</span>
            <select id={`c02-ev-kind-${idx}`} bind:value={item.kind}>
              <option value="sample">Sample description</option>
              <option value="link">Link or online reference</option>
              <option value="assisted_description">Coordinator-assisted description</option>
            </select>
          </label>
          <label class="field-inline" for={`c02-ev-label-${idx}`}>
            <span>Short title</span>
            <input id={`c02-ev-label-${idx}`} type="text" required bind:value={item.label} />
          </label>
          <label class="field-inline" for={`c02-ev-summary-${idx}`}>
            <span>Brief description</span>
            <textarea id={`c02-ev-summary-${idx}`} required bind:value={item.summary}></textarea>
          </label>
          <label class="check-field">
            <input type="checkbox" bind:checked={item.approvedForPublic} />
            <span>Allow this work sample on my public directory profile</span>
          </label>
        </fieldset>
      {/each}

      <div class="action-row">
        <button type="button" class="btn btn-secondary" onclick={addEvidence}>Add work sample</button>
        <button type="submit" class="btn btn-primary" disabled={saving}>
          {saving ? 'Saving…' : 'Save profile changes'}
        </button>
      </div>
    </form>

    <form class="public-card profile-form" novalidate onsubmit={handleWithdrawal}>
      <h2>Request record withdrawal</h2>
      <p class="muted">
        Submitting a withdrawal request immediately turns off your public directory listing and asks the council to
        process your withdrawal.
      </p>

      {#if withdrawalSuccess}
        <Notice tone="success" title={withdrawalSuccess} />
      {/if}
      {#if withdrawalError}
        <Notice tone="danger" role="alert" title={withdrawalError} />
      {/if}

      <label class="field-inline" for="c02-withdrawal-reason">
        <span>Reason for withdrawal request</span>
        <textarea
          id="c02-withdrawal-reason"
          required
          bind:value={withdrawalReason}
          placeholder="Explain why you want to withdraw your record."
        ></textarea>
      </label>

      <div class="action-row">
        <button type="submit" class="btn btn-secondary" disabled={withdrawalSubmitting}>
          {withdrawalSubmitting ? 'Submitting…' : 'Submit withdrawal request'}
        </button>
      </div>
    </form>

    <section class="public-card profile-form" aria-labelledby="dsar-heading">
      <h2 id="dsar-heading">Your data rights (RA 10173)</h2>
      <p class="muted">
        Download a copy of your account, creative record, uploaded evidence metadata, referrals, cases, and visible
        history as JSON. Council-only internal notes are excluded.
      </p>
      {#if exportDataSuccess}
        <Notice tone="success" title={exportDataSuccess} />
      {/if}
      {#if exportDataError}
        <Notice tone="danger" role="alert" title="Export failed">
          <p>{exportDataError}</p>
        </Notice>
      {/if}
      <div class="action-row">
        <button
          type="button"
          class="btn btn-secondary"
          disabled={exportingData}
          onclick={() => void handleExportMyData()}
        >
          {exportingData ? 'Preparing export…' : 'Download my data (JSON)'}
        </button>
      </div>
    </section>
  {/if}
</section>

<style>
  .visibility-card,
  .profile-form {
    display: grid;
    gap: var(--space-4);
  }

  .vis-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .evidence-group {
    display: grid;
    gap: var(--space-3);
    margin: 0;
    padding: var(--space-4) 0 0;
    border: 0;
    border-top: 1px solid var(--color-divider);
  }

  .profile-form :global(.check-field),
  .profile-form :global(.choice-row) {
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

  .profile-form :global(.check-field input),
  .profile-form :global(.choice-row input) {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--color-accent);
  }

  .upload-box {
    display: grid;
    gap: var(--space-2);
    padding: var(--space-4);
    border: 1px solid var(--color-divider);
    border-radius: var(--radius);
    background: var(--color-surface-muted);
  }

  .upload-status {
    color: var(--tone-success-ink);
    font-size: var(--text-sm);
    font-weight: 600;
    margin: 0;
  }

  .field-error {
    color: var(--tone-danger-ink);
    font-size: var(--text-sm);
    font-weight: 600;
    margin: 0;
  }
</style>
