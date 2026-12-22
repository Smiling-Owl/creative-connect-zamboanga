<script lang="ts">
  import { tick } from 'svelte';
  import {
    api,
    ApiClientError,
    type ClaimTokenResponse,
    type CoordinatorRecordResponse,
    type DomainTaxonomyEntry,
    type EvidenceItem,
    type FollowupMode,
  } from '../lib/api';
  import { createEmptyEvidence, parseCommaList } from '../lib/intakeDraft.svelte';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';

  interface Props {
    recordId: string;
    taxonomy: DomainTaxonomyEntry[];
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { recordId, taxonomy, onNavigate }: Props = $props();

  let detail = $state<CoordinatorRecordResponse | null>(null);
  let loading = $state(true);
  let loadError = $state<string | null>(null);

  // Follow-up note form
  let noteText = $state('');
  let noteSaving = $state(false);
  let noteError = $state<string | null>(null);
  let noteSuccess = $state<string | null>(null);

  // Consented profile update form
  let displayName = $state('');
  let legalName = $state('');
  let domain = $state('');
  let subsector = $state('');
  let practice = $state('');
  let skillsText = $state('');
  let generalLocation = $state('');
  let interestsText = $state('');
  let followupMode = $state<FollowupMode>('coordinator_mediated');
  let followupChannel = $state('');
  let evidenceItems = $state<EvidenceItem[]>([]);
  let nextEvId = $state(2);
  let creativeConsented = $state(false);
  let updateSaving = $state(false);
  let updateError = $state<string | null>(null);
  let updateSuccess = $state<string | null>(null);
  let updateErrorEl = $state<HTMLDivElement | null>(null);

  // Claim token state
  let issuingToken = $state(false);
  let tokenError = $state<string | null>(null);
  let issuedToken = $state<ClaimTokenResponse | null>(null);

  const subsectors = $derived(
    taxonomy.find((entry) => entry.domain === domain)?.subsectors ?? [],
  );

  function hydrate(resp: CoordinatorRecordResponse) {
    const rec = resp.record;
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
    nextEvId = evidenceItems.length + 1;
    creativeConsented = false;
  }

  async function loadRecord(id: string) {
    loading = true;
    loadError = null;
    try {
      const resp = await api.coordinatorRecord(id);
      detail = resp;
      hydrate(resp);
    } catch (err) {
      loadError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load this assisted record right now.';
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
    evidenceItems = [...evidenceItems, createEmptyEvidence(nextEvId++)];
  }

  function removeEvidence(id: string) {
    if (evidenceItems.length <= 1) return;
    evidenceItems = evidenceItems.filter((item) => item.id !== id);
  }

  async function handleAddNote(event: SubmitEvent) {
    event.preventDefault();
    if (!detail) return;
    noteError = null;
    noteSuccess = null;

    if (!noteText.trim()) {
      noteError = 'Enter a follow-up note before submitting.';
      return;
    }

    noteSaving = true;
    try {
      await api.addCoordinatorNote(detail.record.id, noteText.trim());
      noteText = '';
      noteSuccess = 'Follow-up note added to the audit timeline.';
      await loadRecord(detail.record.id);
    } catch (err) {
      noteError =
        err instanceof ApiClientError ? err.message : 'Unable to save follow-up note right now.';
    } finally {
      noteSaving = false;
    }
  }

  async function handleProfileUpdate(event: SubmitEvent) {
    event.preventDefault();
    if (!detail) return;
    updateError = null;
    updateSuccess = null;

    if (!creativeConsented) {
      updateError =
        'Confirm that the creative explicitly consented to this profile update before saving.';
      await tick();
      updateErrorEl?.focus();
      return;
    }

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
      updateError = 'Complete all required profile fields and at least one work sample.';
      await tick();
      updateErrorEl?.focus();
      return;
    }

    updateSaving = true;
    try {
      await api.updateCoordinatorProfile(detail.record.id, {
        baseVersion: detail.record.version,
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
        acknowledgedInfoUse: detail.record.acknowledgedInfoUse,
        creativeConsented: true,
      });
      updateSuccess = 'Consented profile update saved and recorded in the audit timeline.';
      await loadRecord(detail.record.id);
    } catch (err) {
      updateError =
        err instanceof ApiClientError
          ? err.message
          : 'Could not save the consented profile update right now.';
      await tick();
      updateErrorEl?.focus();
    } finally {
      updateSaving = false;
    }
  }

  async function handleIssueClaimToken() {
    if (!detail) return;
    tokenError = null;
    issuingToken = true;
    try {
      issuedToken = await api.issueClaimToken(detail.record.id);
      await loadRecord(detail.record.id);
    } catch (err) {
      tokenError =
        err instanceof ApiClientError
          ? err.message
          : 'Could not issue an account claim token right now.';
    } finally {
      issuingToken = false;
    }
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
    issuedToken = null;
    void loadRecord(recordId);
  });
</script>

<section class="public-stack" aria-labelledby="assisted-record-heading">
  <header class="page-header">
    <p class="view-id">F02</p>
    <h1 id="assisted-record-heading">
      {detail ? detail.record.displayName : 'Assisted record & follow-up'}
    </h1>
    <p class="lead">
      Record follow-up notes, relay consented profile updates, or issue a one-time account claim token.
    </p>
  </header>

  <div class="action-row">
    <a class="btn btn-secondary" href="/coordinator" onclick={(e) => onNavigate('/coordinator', e)}>
      Back to coordinator workspace
    </a>
  </div>

  {#if loading}
    <div class="public-card">
      <LoadingSkeleton lines={4} label="Loading assisted record…" />
    </div>
  {:else if loadError}
    <Notice tone="danger" role="alert" title="Could not open assisted record">
      <p>{loadError}</p>
    </Notice>
  {:else if detail}
    <article class="public-card">
      <div class="record-heading">
        <div>
          <h2>Record summary</h2>
          <p class="muted">
            Reference: <strong>{detail.record.councilReference ?? 'Pending'}</strong> · Version v{detail.record.version}
          </p>
        </div>
        <div class="badge-row">
          <Badge label={detail.record.appState.replace(/_/g, ' ')} tone="info" />
          <Badge
            label={`Account: ${detail.record.accountState}`}
            tone={detail.record.accountState === 'active' ? 'success' : 'neutral'}
          />
        </div>
      </div>

      <dl class="detail-list">
        <dt>Display name</dt>
        <dd>{detail.record.displayName}</dd>
        <dt>Council record name (private)</dt>
        <dd>{detail.record.legalName}</dd>
        <dt>Classification</dt>
        <dd>{detail.record.domain} · {detail.record.subsector}</dd>
        <dt>Specific practice</dt>
        <dd>{detail.record.practice}</dd>
        <dt>General location</dt>
        <dd>{detail.record.generalLocation}</dd>
        <dt>Follow-up route</dt>
        <dd>
          {detail.record.followupMode === 'coordinator_mediated'
            ? 'Coordinator-mediated'
            : detail.record.followupChannel ?? 'Own channel'}
        </dd>
      </dl>
    </article>

    <section class="public-card" aria-labelledby="claim-token-heading">
      <h2 id="claim-token-heading">Account claim token</h2>
      {#if detail.record.userId || detail.record.accountState === 'active'}
        <Notice tone="success" title="Account already linked">
          <p>This creative already has an active online account linked to this record.</p>
        </Notice>
      {:else}
        <p class="muted">
          Issue a single-use 7-day claim token so the creative can link their own login to this existing record without
          creating a duplicate.
        </p>
        {#if tokenError}
          <Notice tone="danger" role="alert" title={tokenError} />
        {/if}
        {#if issuedToken}
          <Notice tone="success" title="One-time claim token ready for handoff">
            <p>
              <strong>Token:</strong> <code>{issuedToken.token}</code>
            </p>
            <p class="muted">
              Expires: {formatTimestamp(issuedToken.expiresAt)} · Give this token directly to the creative to enter on
              the Claim assisted record screen.
            </p>
          </Notice>
        {/if}
        <div class="action-row">
          <button
            type="button"
            class="btn btn-primary"
            disabled={issuingToken}
            onclick={() => void handleIssueClaimToken()}
          >
            {issuingToken ? 'Issuing token…' : 'Issue one-time claim token'}
          </button>
        </div>
      {/if}
    </section>

    <form class="public-card relay-form" novalidate onsubmit={handleAddNote}>
      <h2>Add follow-up note</h2>
      <p class="muted">
        Logged in the audit timeline under your coordinator actor ID. Never published in the public directory.
      </p>
      {#if noteSuccess}
        <Notice tone="success" title={noteSuccess} />
      {/if}
      {#if noteError}
        <Notice tone="danger" role="alert" title={noteError} />
      {/if}
      <label class="field-inline" for="f02-note">
        <span>Follow-up note</span>
        <textarea
          id="f02-note"
          required
          bind:value={noteText}
          placeholder="Record outreach, verbal confirmation, or assistance provided."
        ></textarea>
      </label>
      <div class="action-row">
        <button type="submit" class="btn btn-primary" disabled={noteSaving}>
          {noteSaving ? 'Saving note…' : 'Save follow-up note'}
        </button>
      </div>
    </form>

    <form class="public-card relay-form" novalidate onsubmit={handleProfileUpdate}>
      <h2>Consented profile update</h2>
      <p class="muted">
        Coordinators can relay profile corrections with the creative's explicit consent. Coordinators cannot approve
        applications or turn on public listing on a creative's behalf.
      </p>

      {#if updateSuccess}
        <Notice tone="success" title={updateSuccess} />
      {/if}
      {#if updateError}
        <div class="notice notice-danger" role="alert" tabindex="-1" bind:this={updateErrorEl}>
          <p class="notice-title">Could not save profile update</p>
          <p>{updateError}</p>
        </div>
      {/if}

      <label class="field-inline" for="f02-display-name">
        <span>Display name</span>
        <input id="f02-display-name" type="text" required bind:value={displayName} />
      </label>

      <label class="field-inline" for="f02-legal-name">
        <span>Full name (private)</span>
        <input id="f02-legal-name" type="text" required bind:value={legalName} />
      </label>

      <label class="field-inline" for="f02-domain">
        <span>Creative domain</span>
        <select id="f02-domain" required bind:value={domain} onchange={handleDomainChange}>
          <option value="">Select a domain</option>
          {#each taxonomy as entry (entry.domain)}
            <option value={entry.domain}>{entry.domain}</option>
          {/each}
        </select>
      </label>

      <label class="field-inline" for="f02-subsector">
        <span>Creative sub-sector</span>
        <select id="f02-subsector" required disabled={!domain} bind:value={subsector}>
          <option value="">Select a sub-sector</option>
          {#each subsectors as sub (sub)}
            <option value={sub}>{sub}</option>
          {/each}
        </select>
      </label>

      <label class="field-inline" for="f02-practice">
        <span>Specific creative practice</span>
        <input id="f02-practice" type="text" required bind:value={practice} />
      </label>

      <label class="field-inline" for="f02-skills">
        <span>Skills (comma-separated)</span>
        <input id="f02-skills" type="text" required bind:value={skillsText} />
      </label>

      <label class="field-inline" for="f02-location">
        <span>General location</span>
        <input id="f02-location" type="text" required bind:value={generalLocation} />
      </label>

      <label class="field-inline" for="f02-interests">
        <span>Interests (optional, comma-separated)</span>
        <input id="f02-interests" type="text" bind:value={interestsText} />
      </label>

      <fieldset class="intake-fieldset">
        <legend>Follow-up arrangement</legend>
        <label class="choice-row">
          <input type="radio" name="f02FollowupMode" value="coordinator_mediated" bind:group={followupMode} />
          <span>Coordinator-mediated follow-up</span>
        </label>
        <label class="choice-row">
          <input type="radio" name="f02FollowupMode" value="own_channel" bind:group={followupMode} />
          <span>Creative's own contact channel</span>
        </label>
      </fieldset>

      {#if followupMode === 'own_channel'}
        <label class="field-inline" for="f02-followup-channel">
          <span>Follow-up channel (private)</span>
          <input id="f02-followup-channel" type="text" required bind:value={followupChannel} />
        </label>
      {/if}

      {#each evidenceItems as item, idx (item.id)}
        <fieldset class="evidence-group">
          <div class="record-heading">
            <legend>Work sample {idx + 1}</legend>
            {#if evidenceItems.length > 1}
              <button type="button" class="btn btn-secondary" onclick={() => removeEvidence(item.id)}>
                Remove
              </button>
            {/if}
          </div>
          <label class="field-inline" for={`f02-ev-kind-${idx}`}>
            <span>Type</span>
            <select id={`f02-ev-kind-${idx}`} bind:value={item.kind}>
              <option value="assisted_description">Coordinator-assisted description</option>
              <option value="sample">Sample description</option>
              <option value="link">Link or online reference</option>
            </select>
          </label>
          <label class="field-inline" for={`f02-ev-label-${idx}`}>
            <span>Short title</span>
            <input id={`f02-ev-label-${idx}`} type="text" required bind:value={item.label} />
          </label>
          <label class="field-inline" for={`f02-ev-summary-${idx}`}>
            <span>Description</span>
            <textarea id={`f02-ev-summary-${idx}`} required bind:value={item.summary}></textarea>
          </label>
        </fieldset>
      {/each}

      <label class="check-field" for="f02-consent">
        <input id="f02-consent" type="checkbox" bind:checked={creativeConsented} />
        <span>
          <strong>Required:</strong> The creative reviewed and explicitly consented to these profile changes.
        </span>
      </label>

      <div class="action-row">
        <button type="button" class="btn btn-secondary" onclick={addEvidence}>Add work sample</button>
        <button type="submit" class="btn btn-primary" disabled={updateSaving}>
          {updateSaving ? 'Saving update…' : 'Save consented update'}
        </button>
      </div>
    </form>

    <section class="public-card" aria-labelledby="f02-history-heading">
      <h2 id="f02-history-heading">Audit timeline</h2>
      {#if detail.history.length === 0}
        <EmptyState
          title="No audit events recorded yet."
          body="Follow-up notes, consented updates, and claim token actions will appear here."
        />
      {:else}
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
      {/if}
    </section>
  {/if}
</section>

<style>
  .badge-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .evidence-group {
    display: grid;
    gap: var(--space-3);
    margin: 0;
    padding: var(--space-4) 0 0;
    border: 0;
    border-top: 1px solid var(--color-divider);
  }

  .relay-form {
    display: grid;
    gap: var(--space-3);
  }

  .relay-form :global(.check-field) {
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

  .relay-form :global(.check-field input) {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--color-accent);
  }
</style>
