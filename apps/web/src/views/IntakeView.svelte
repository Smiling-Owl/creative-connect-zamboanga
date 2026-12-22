<script lang="ts">
  import { tick } from 'svelte';
  import { api, ApiClientError, type DomainTaxonomyEntry, type EvidenceItem } from '../lib/api';
  import { auth } from '../lib/auth.svelte';
  import {
    intakeDraft,
    validateIntakeStep,
    type IntakeFieldError,
    type IntakeStep,
  } from '../lib/intakeDraft.svelte';
  import type { RoutePath } from '../lib/router.svelte';

  interface Props {
    taxonomy: DomainTaxonomyEntry[];
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { taxonomy, onNavigate }: Props = $props();

  let fieldErrors = $state<IntakeFieldError[]>([]);
  let errorSummaryEl = $state<HTMLDivElement | null>(null);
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
        creativeRecordId: intakeDraft.data.editingRecordId ?? undefined,
        approvedForPublic: uploadApprovedForPublic,
      });
      const newItem: EvidenceItem = {
        id: uploaded.id,
        kind: 'sample',
        label: uploaded.originalFilename,
        summary: `Uploaded sample (${uploaded.contentType}${uploaded.exifStripped ? ', EXIF stripped' : ''})`,
        approvedForPublic: uploaded.approvedForPublic,
      };
      const first = intakeDraft.data.evidenceItems[0];
      if (
        intakeDraft.data.evidenceItems.length === 1 &&
        first &&
        !first.label.trim() &&
        !first.summary.trim()
      ) {
        intakeDraft.data.evidenceItems = [newItem];
      } else {
        intakeDraft.data.evidenceItems = [...intakeDraft.data.evidenceItems, newItem];
      }
      uploadStatus = `Uploaded "${uploaded.originalFilename}"${uploaded.exifStripped ? ' (EXIF metadata stripped)' : ''}.`;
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

  const steps: { num: IntakeStep; label: string }[] = [
    { num: 1, label: '1. Identity' },
    { num: 2, label: '2. Creative practice' },
    { num: 3, label: '3. Work evidence' },
  ];

  const subsectors = $derived(
    taxonomy.find((entry) => entry.domain === intakeDraft.data.domain)?.subsectors ?? [],
  );

  function errorFor(fieldId: string): string | undefined {
    return fieldErrors.find((err) => err.fieldId === fieldId)?.message;
  }

  function handleDomainChange() {
    if (!subsectors.includes(intakeDraft.data.subsector)) {
      intakeDraft.data.subsector = '';
    }
  }

  async function focusErrors() {
    await tick();
    errorSummaryEl?.focus();
  }

  function jumpToStep(target: IntakeStep) {
    fieldErrors = [];
    intakeDraft.setStep(target);
  }

  async function handleNextStep(event: SubmitEvent) {
    event.preventDefault();
    const errors = validateIntakeStep(intakeDraft.data.step, intakeDraft.data, auth.role);
    fieldErrors = errors;
    if (errors.length > 0) {
      await focusErrors();
      return;
    }
    if (intakeDraft.data.step < 3) {
      intakeDraft.setStep((intakeDraft.data.step + 1) as IntakeStep);
    } else {
      onNavigate('/apply/review');
    }
  }

  function handlePrevStep() {
    fieldErrors = [];
    if (intakeDraft.data.step > 1) {
      intakeDraft.setStep((intakeDraft.data.step - 1) as IntakeStep);
    }
  }
</script>

<section class="intake-layout" aria-labelledby="intake-heading">
  <header class="page-header">
    <p class="view-id">R01</p>
    <h1 id="intake-heading">
      {intakeDraft.data.editingRecordId ? 'Update creative application' : 'Creative intake'}
    </h1>
    <p class="lead">
      {auth.role === 'coordinator'
        ? 'Assisted intake on behalf of a creative at your assigned hub site. No portfolio URL or business permit is required.'
        : 'Tell the council about your creative practice. No online portfolio or business permit is required.'}
    </p>
  </header>

  <nav class="intake-stepper" aria-label="Intake steps">
    <ol>
      {#each steps as item (item.num)}
        <li>
          <button
            type="button"
            class={[
              'step-button',
              intakeDraft.data.step === item.num && 'is-current',
              intakeDraft.data.step > item.num && 'is-complete',
            ]}
            aria-current={intakeDraft.data.step === item.num ? 'step' : undefined}
            onclick={() => jumpToStep(item.num)}
          >
            <span class="step-dot" aria-hidden="true">
              {intakeDraft.data.step > item.num ? '✓' : item.num}
            </span>
            <span>{item.label.replace(/^\d+\.\s*/, '')}</span>
          </button>
        </li>
      {/each}
    </ol>
  </nav>

  {#if fieldErrors.length > 0}
    <div class="notice notice-danger" role="alert" tabindex="-1" bind:this={errorSummaryEl}>
      <p class="notice-title">Please fix the following before continuing</p>
      <ul class="error-summary-list">
        {#each fieldErrors as err (err.fieldId)}
          <li><a href={`#${err.fieldId}`}>{err.message}</a></li>
        {/each}
      </ul>
    </div>
  {/if}

  <form class="public-card intake-form" novalidate onsubmit={handleNextStep}>
    {#if intakeDraft.data.step === 1}
      <h2>Step 1: Identity &amp; follow-up arrangement</h2>

      <label class="field-inline" for="intake-display-name">
        <span>Display name</span>
        <span id="intake-display-name-hint" class="field-hint">
          The name you use for your creative work. Shown in the directory only if you opt in.
        </span>
        <input
          id="intake-display-name"
          type="text"
          required
          bind:value={intakeDraft.data.displayName}
          aria-invalid={errorFor('intake-display-name') ? 'true' : undefined}
          aria-describedby={errorFor('intake-display-name')
            ? 'intake-display-name-hint intake-display-name-error'
            : 'intake-display-name-hint'}
        />
        {#if errorFor('intake-display-name')}
          <span id="intake-display-name-error" class="field-error">{errorFor('intake-display-name')}</span>
        {/if}
      </label>

      <label class="field-inline" for="intake-legal-name">
        <span>Full name for the council record (private)</span>
        <span id="intake-legal-name-hint" class="field-hint">
          Used only for council verification. Never shown in the public directory.
        </span>
        <input
          id="intake-legal-name"
          type="text"
          required
          bind:value={intakeDraft.data.legalName}
          aria-invalid={errorFor('intake-legal-name') ? 'true' : undefined}
          aria-describedby={errorFor('intake-legal-name')
            ? 'intake-legal-name-hint intake-legal-name-error'
            : 'intake-legal-name-hint'}
        />
        {#if errorFor('intake-legal-name')}
          <span id="intake-legal-name-error" class="field-error">{errorFor('intake-legal-name')}</span>
        {/if}
      </label>

      <fieldset id="intake-followup-mode" class="intake-fieldset">
        <legend>Follow-up arrangement</legend>
        <label class="choice-row">
          <input
            type="radio"
            name="followupMode"
            value="own_channel"
            bind:group={intakeDraft.data.followupMode}
          />
          <span>Follow up directly through my own contact channel (private — never published)</span>
        </label>
        {#if auth.role === 'coordinator'}
          <label class="choice-row">
            <input
              type="radio"
              name="followupMode"
              value="coordinator_mediated"
              bind:group={intakeDraft.data.followupMode}
            />
            <span>Follow up through me as the assigned coordinator at this hub site</span>
          </label>
        {/if}
        {#if errorFor('intake-followup-mode')}
          <span class="field-error">{errorFor('intake-followup-mode')}</span>
        {/if}
      </fieldset>

      {#if intakeDraft.data.followupMode === 'own_channel'}
        <label class="field-inline" for="intake-followup-channel">
          <span>Follow-up contact channel (private)</span>
          <span id="intake-followup-channel-hint" class="field-hint">
            For example, an email address, SMS number, or barangay desk message route. Never shown publicly.
          </span>
          <input
            id="intake-followup-channel"
            type="text"
            required
            placeholder="e.g., email or SMS route"
            bind:value={intakeDraft.data.followupChannel}
            aria-invalid={errorFor('intake-followup-channel') ? 'true' : undefined}
            aria-describedby={errorFor('intake-followup-channel')
              ? 'intake-followup-channel-hint intake-followup-channel-error'
              : 'intake-followup-channel-hint'}
          />
          {#if errorFor('intake-followup-channel')}
            <span id="intake-followup-channel-error" class="field-error">
              {errorFor('intake-followup-channel')}
            </span>
          {/if}
        </label>
      {/if}
    {:else if intakeDraft.data.step === 2}
      <h2>Step 2: Creative practice, skills &amp; general location</h2>

      <label class="field-inline" for="intake-domain">
        <span>Creative domain (RA 11904)</span>
        <select
          id="intake-domain"
          required
          bind:value={intakeDraft.data.domain}
          onchange={handleDomainChange}
          aria-invalid={errorFor('intake-domain') ? 'true' : undefined}
          aria-describedby={errorFor('intake-domain') ? 'intake-domain-error' : undefined}
        >
          <option value="">Select a creative domain</option>
          {#each taxonomy as entry (entry.domain)}
            <option value={entry.domain}>{entry.domain}</option>
          {/each}
        </select>
        {#if errorFor('intake-domain')}
          <span id="intake-domain-error" class="field-error">{errorFor('intake-domain')}</span>
        {/if}
      </label>

      <label class="field-inline" for="intake-subsector">
        <span>Creative sub-sector</span>
        <span id="intake-subsector-hint" class="field-hint">
          Demo list from RA 11904 Section 3 (pending council confirmation).
        </span>
        <select
          id="intake-subsector"
          required
          disabled={!intakeDraft.data.domain}
          bind:value={intakeDraft.data.subsector}
          aria-invalid={errorFor('intake-subsector') ? 'true' : undefined}
          aria-describedby={errorFor('intake-subsector')
            ? 'intake-subsector-hint intake-subsector-error'
            : 'intake-subsector-hint'}
        >
          <option value="">
            {intakeDraft.data.domain ? 'Select a sub-sector' : 'Choose a domain first'}
          </option>
          {#each subsectors as sub (sub)}
            <option value={sub}>{sub}</option>
          {/each}
        </select>
        {#if errorFor('intake-subsector')}
          <span id="intake-subsector-error" class="field-error">{errorFor('intake-subsector')}</span>
        {/if}
      </label>

      <label class="field-inline" for="intake-practice">
        <span>Specific creative practice</span>
        <span id="intake-practice-hint" class="field-hint">
          Describe what you make or do in plain words (for example, textile weaving, mural painting, or video editing).
        </span>
        <input
          id="intake-practice"
          type="text"
          required
          bind:value={intakeDraft.data.practice}
          aria-invalid={errorFor('intake-practice') ? 'true' : undefined}
          aria-describedby={errorFor('intake-practice')
            ? 'intake-practice-hint intake-practice-error'
            : 'intake-practice-hint'}
        />
        {#if errorFor('intake-practice')}
          <span id="intake-practice-error" class="field-error">{errorFor('intake-practice')}</span>
        {/if}
      </label>

      <label class="field-inline" for="intake-skills">
        <span>Skills (comma-separated)</span>
        <span id="intake-skills-hint" class="field-hint">
          List at least one skill (for example: handloom weaving, natural dyeing, pattern design).
        </span>
        <input
          id="intake-skills"
          type="text"
          required
          bind:value={intakeDraft.data.skillsText}
          aria-invalid={errorFor('intake-skills') ? 'true' : undefined}
          aria-describedby={errorFor('intake-skills')
            ? 'intake-skills-hint intake-skills-error'
            : 'intake-skills-hint'}
        />
        {#if errorFor('intake-skills')}
          <span id="intake-skills-error" class="field-error">{errorFor('intake-skills')}</span>
        {/if}
      </label>

      <label class="field-inline" for="intake-location">
        <span>General location</span>
        <span id="intake-location-hint" class="field-hint">
          Your barangay, district, or general area. Do not enter a street address.
        </span>
        <input
          id="intake-location"
          type="text"
          required
          placeholder="e.g., Area 1, Area 2, or barangay name"
          bind:value={intakeDraft.data.generalLocation}
          aria-invalid={errorFor('intake-location') ? 'true' : undefined}
          aria-describedby={errorFor('intake-location')
            ? 'intake-location-hint intake-location-error'
            : 'intake-location-hint'}
        />
        {#if errorFor('intake-location')}
          <span id="intake-location-error" class="field-error">{errorFor('intake-location')}</span>
        {/if}
      </label>

      <label class="field-inline" for="intake-interests">
        <span>Support or opportunity interests (optional, comma-separated)</span>
        <span id="intake-interests-hint" class="field-hint">
          For example: exhibitions, workshops, materials grant, IP clinic.
        </span>
        <input
          id="intake-interests"
          type="text"
          bind:value={intakeDraft.data.interestsText}
          aria-describedby="intake-interests-hint"
        />
      </label>
    {:else}
      <h2>Step 3: Work evidence</h2>
      <p class="muted">
        Add at least one example of your creative work. An online portfolio URL or business permit is never required —
        a plain description of a sample or a coordinator's assisted note works just as well.
      </p>

      <div class="upload-box">
        <label class="field-inline" for="intake-file-upload">
          <span>Upload optional work sample file (JPEG, PNG, WebP, or PDF)</span>
          <span id="intake-file-upload-hint" class="field-hint">
            Optional — max 5 MB; JPEG/PNG/WebP EXIF metadata is stripped automatically; text descriptions remain valid
            with no file required.
          </span>
          <input
            id="intake-file-upload"
            type="file"
            accept="image/jpeg,image/png,image/webp,application/pdf"
            disabled={uploadingFile}
            aria-describedby="intake-file-upload-hint"
            onchange={(e) => void handleFileUpload(e)}
          />
        </label>
        <label class="check-field" for="intake-upload-public">
          <input
            id="intake-upload-public"
            type="checkbox"
            bind:checked={uploadApprovedForPublic}
          />
          <span>Allow uploaded file on my public directory profile if I opt in</span>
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

      {#each intakeDraft.data.evidenceItems as item, idx (item.id)}
        <fieldset class="evidence-group">
          <div class="evidence-group-head">
            <legend>Work sample {idx + 1}</legend>
            {#if intakeDraft.data.evidenceItems.length > 1}
              <button
                type="button"
                class="btn btn-secondary"
                onclick={() => intakeDraft.removeEvidence(item.id)}
              >
                Remove sample {idx + 1}
              </button>
            {/if}
          </div>

          <label class="field-inline" for={`evidence-kind-${idx}`}>
            <span>Evidence type</span>
            <select id={`evidence-kind-${idx}`} bind:value={item.kind}>
              <option value="sample">Sample description</option>
              <option value="link">Link or online reference</option>
              <option value="assisted_description">Coordinator-assisted description</option>
            </select>
          </label>

          <label class="field-inline" for={`evidence-label-${idx}`}>
            <span>Short title</span>
            <input
              id={`evidence-label-${idx}`}
              type="text"
              required
              placeholder="e.g., Community mural project (2025)"
              bind:value={item.label}
              aria-invalid={errorFor(`evidence-label-${idx}`) ? 'true' : undefined}
              aria-describedby={errorFor(`evidence-label-${idx}`)
                ? `evidence-label-${idx}-error`
                : undefined}
            />
            {#if errorFor(`evidence-label-${idx}`)}
              <span id={`evidence-label-${idx}-error`} class="field-error">
                {errorFor(`evidence-label-${idx}`)}
              </span>
            {/if}
          </label>

          <label class="field-inline" for={`evidence-summary-${idx}`}>
            <span>Brief description</span>
            <textarea
              id={`evidence-summary-${idx}`}
              required
              placeholder="Describe what you created, materials used, or where it was shown."
              bind:value={item.summary}
              aria-invalid={errorFor(`evidence-summary-${idx}`) ? 'true' : undefined}
              aria-describedby={errorFor(`evidence-summary-${idx}`)
                ? `evidence-summary-${idx}-error`
                : undefined}
            ></textarea>
            {#if errorFor(`evidence-summary-${idx}`)}
              <span id={`evidence-summary-${idx}-error`} class="field-error">
                {errorFor(`evidence-summary-${idx}`)}
              </span>
            {/if}
          </label>

          <label class="check-field">
            <input type="checkbox" bind:checked={item.approvedForPublic} />
            <span>Allow this work sample to appear on my public directory profile if I opt in</span>
          </label>
        </fieldset>
      {/each}

      <div class="action-row">
        <button type="button" class="btn btn-secondary" onclick={() => intakeDraft.addEvidence()}>
          Add another work sample
        </button>
      </div>
    {/if}

    <div class="action-row intake-nav-row">
      {#if intakeDraft.data.step > 1}
        <button type="button" class="btn btn-secondary" onclick={handlePrevStep}>Previous step</button>
      {/if}
      <button type="submit" class="btn btn-primary">
        {intakeDraft.data.step < 3 ? 'Continue to next step' : 'Review & privacy choices'}
      </button>
    </div>
  </form>
</section>

<style>
  .intake-layout {
    display: grid;
    gap: var(--space-5);
    max-width: var(--reading-max);
  }

  .intake-stepper ol {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-2);
    margin: 0;
    padding: var(--space-2);
    list-style: none;
    border-radius: var(--radius-lg);
    background: var(--color-track);
  }

  .intake-stepper li {
    min-width: 0;
  }

  .step-button {
    width: 100%;
    min-height: var(--tap-min);
    display: inline-flex;
    align-items: center;
    justify-content: flex-start;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--color-ink-muted);
    font: inherit;
    font-size: var(--text-sm);
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }

  .step-button:hover {
    color: var(--color-ink);
    background: var(--color-surface-muted);
  }

  .step-button.is-current {
    background: var(--color-surface);
    color: var(--color-ink);
    font-weight: 700;
    box-shadow: var(--shadow-card);
  }

  .step-button.is-complete {
    color: var(--tone-success-ink);
  }

  .step-dot {
    flex: none;
    width: 24px;
    height: 24px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 999px;
    background: var(--color-divider);
    color: var(--color-ink);
    font-size: var(--text-eyebrow);
    font-weight: 700;
  }

  .step-button.is-current .step-dot {
    background: var(--area);
    color: var(--color-ink);
  }

  .step-button.is-complete .step-dot {
    background: var(--tone-success-bg);
    color: var(--tone-success-ink);
  }

  @media (min-width: 640px) {
    .intake-stepper ol {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      border-radius: 999px;
    }

    .step-button {
      justify-content: center;
      text-align: center;
    }
  }

  .intake-form {
    display: grid;
    gap: var(--space-4);
  }

  .intake-fieldset {
    display: grid;
    gap: var(--space-2);
    margin: 0;
    padding: var(--space-3) 0 0;
    border: 0;
    border-top: 1px solid var(--color-divider);
  }

  .intake-fieldset legend {
    font-weight: 700;
    padding: 0;
    margin-bottom: var(--space-1);
  }

  .intake-form :global(.choice-row),
  .intake-form :global(.check-field) {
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

  .intake-form :global(.choice-row:hover),
  .intake-form :global(.check-field:hover) {
    background: var(--color-surface-muted);
  }

  .intake-form :global(.choice-row input),
  .intake-form :global(.check-field input) {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--color-accent);
  }

  .field-error {
    color: var(--tone-danger-ink);
    font-size: var(--text-sm);
    font-weight: 600;
  }

  .error-summary-list {
    margin: var(--space-2) 0 0;
    padding-left: 1.25rem;
  }

  .error-summary-list a {
    color: inherit;
    font-weight: 600;
  }

  .evidence-group {
    display: grid;
    gap: var(--space-3);
    margin: 0;
    padding: var(--space-4) 0 0;
    border: 0;
    border-top: 1px solid var(--color-divider);
  }

  .evidence-group-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .evidence-group-head legend {
    font-weight: 700;
    padding: 0;
  }

  .intake-nav-row {
    border-top: 1px solid var(--color-divider);
    padding-top: var(--space-4);
  }

  .upload-box {
    display: grid;
    gap: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--color-divider);
    border-radius: var(--radius-md);
    background: var(--color-surface-muted);
  }

  .upload-status {
    color: var(--tone-success-ink);
    font-size: var(--text-sm);
    font-weight: 600;
    margin: 0;
  }
</style>
