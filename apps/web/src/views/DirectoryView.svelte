<script lang="ts">
  import { onMount } from 'svelte';
  import {
    api,
    ApiClientError,
    type DomainTaxonomyEntry,
    type PublicCreativeProfile,
  } from '../lib/api';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';

  interface Props {
    taxonomy: DomainTaxonomyEntry[];
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { taxonomy, onNavigate }: Props = $props();

  let selectedDomain = $state('');
  let selectedSubsector = $state('');
  let skillFilter = $state('');
  let locationFilter = $state('');
  let searchText = $state('');

  let profiles = $state<PublicCreativeProfile[]>([]);
  let loading = $state(false);
  let errorMessage = $state<string | null>(null);

  const subsectors = $derived(
    taxonomy.find((entry) => entry.domain === selectedDomain)?.subsectors ?? [],
  );

  const hasActiveFilters = $derived(
    Boolean(
      selectedDomain ||
        selectedSubsector ||
        skillFilter.trim() ||
        locationFilter.trim() ||
        searchText.trim(),
    ),
  );

  function handleDomainChange() {
    if (!subsectors.includes(selectedSubsector)) {
      selectedSubsector = '';
    }
  }

  async function loadDirectory() {
    loading = true;
    errorMessage = null;
    try {
      profiles = await api.directory({
        domain: selectedDomain || undefined,
        subsector: selectedSubsector || undefined,
        skill: skillFilter.trim() || undefined,
        location: locationFilter.trim() || undefined,
        q: searchText.trim() || undefined,
      });
    } catch (err) {
      errorMessage =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load directory profiles from the API right now.';
    } finally {
      loading = false;
    }
  }

  function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    void loadDirectory();
  }

  function clearFilters() {
    selectedDomain = '';
    selectedSubsector = '';
    skillFilter = '';
    locationFilter = '';
    searchText = '';
    void loadDirectory();
  }

  onMount(() => {
    void loadDirectory();
  });
</script>

<section class="public-stack" aria-labelledby="directory-heading">
  <header class="page-header">
    <p class="view-id">P02</p>
    <h1 id="directory-heading">Creative directory</h1>
    <p class="lead">
      Only verified, opted-in, public-content-approved profiles appear here. Private contact details and internal
      records are excluded by construction in the Rust API.
    </p>
  </header>

  <form class="public-card directory-filters" onsubmit={handleSubmit}>
    <div class="filter-grid">
      <label class="field-inline" for="directory-domain">
        <span>Creative domain</span>
        <select id="directory-domain" bind:value={selectedDomain} onchange={handleDomainChange}>
          <option value="">All domains</option>
          {#each taxonomy as entry (entry.domain)}
            <option value={entry.domain}>{entry.domain}</option>
          {/each}
        </select>
      </label>

      <label class="field-inline" for="directory-subsector">
        <span>Creative sub-sector</span>
        <select id="directory-subsector" bind:value={selectedSubsector} disabled={!selectedDomain}>
          <option value="">{selectedDomain ? 'All sub-sectors' : 'Choose a domain first'}</option>
          {#each subsectors as sub (sub)}
            <option value={sub}>{sub}</option>
          {/each}
        </select>
      </label>

      <label class="field-inline" for="directory-skill">
        <span>Skill</span>
        <input
          id="directory-skill"
          type="text"
          bind:value={skillFilter}
          placeholder="e.g., weaving, video editing"
        />
      </label>

      <label class="field-inline" for="directory-location">
        <span>General location</span>
        <input
          id="directory-location"
          type="text"
          bind:value={locationFilter}
          placeholder="e.g., Area 1"
        />
      </label>

      <label class="field-inline" for="directory-search">
        <span>Keyword (practice or name)</span>
        <input
          id="directory-search"
          type="search"
          bind:value={searchText}
          placeholder="e.g., illustration, gastronomy"
        />
      </label>
    </div>

    <div class="action-row">
      <button type="submit" class="btn btn-primary" disabled={loading}>
        {loading ? 'Filtering…' : 'Apply filters'}
      </button>
      {#if hasActiveFilters}
        <button type="button" class="btn btn-secondary" disabled={loading} onclick={clearFilters}>
          Clear filters
        </button>
      {/if}
    </div>
  </form>

  {#if errorMessage}
    <Notice tone="danger" role="alert" title="Could not load directory">
      <p>{errorMessage}</p>
    </Notice>
  {/if}

  <p class="muted" role="status" aria-live="polite">
    {#if loading}
      Loading listed creative profiles…
    {:else}
      Showing {profiles.length} {profiles.length === 1 ? 'listed creative' : 'listed creatives'}.
    {/if}
  </p>

  {#if loading}
    <LoadingSkeleton lines={4} label="Loading listed creative profiles…" />
  {:else if profiles.length === 0}
    <EmptyState
      title="No matching creative profiles"
      body={hasActiveFilters
        ? 'Try clearing one or more filters to see all listed creatives.'
        : 'No published creative profiles are listed in PostgreSQL yet.'}
      actionLabel={hasActiveFilters ? 'Clear all filters' : undefined}
      onAction={hasActiveFilters ? clearFilters : undefined}
    />
  {:else if profiles.length > 0}
    <ul class="card-list">
      {#each profiles as profile (profile.id)}
        <li class="public-card directory-card">
          <div class="directory-card-head">
            <div>
              <h2>
                <a href={`/directory/${profile.id}`} onclick={(e) => onNavigate(`/directory/${profile.id}`, e)}>
                  {profile.displayName}
                </a>
              </h2>
              <p class="muted">{profile.domain} · {profile.subsector}</p>
            </div>
            <Badge label={profile.generalLocation} tone="neutral" />
          </div>

          <p>{profile.practice}</p>

          {#if profile.skills.length > 0}
            <ul class="skill-row" aria-label="Skills">
              {#each profile.skills as skill (skill)}
                <li><Badge label={skill} tone="info" /></li>
              {/each}
            </ul>
          {/if}

          <div class="action-row">
            <a
              class="btn btn-secondary"
              href={`/directory/${profile.id}`}
              onclick={(e) => onNavigate(`/directory/${profile.id}`, e)}
            >
              View public profile
            </a>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .directory-filters {
    display: grid;
    gap: var(--space-4);
  }

  .directory-card {
    display: grid;
    gap: var(--space-3);
  }

  .directory-card-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .directory-card-head h2 {
    margin-bottom: var(--space-1);
  }

  .directory-card-head p {
    margin: 0;
  }

  .skill-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    list-style: none;
    margin: 0;
    padding: 0;
  }
</style>
