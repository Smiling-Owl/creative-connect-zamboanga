<script lang="ts">
  import { onMount } from 'svelte';
  import {
    api,
    type DomainTaxonomyEntry,
    type HealthResponse,
    type PublicCreativeProfile,
    type PublicOpportunity,
  } from './lib/api';
  import { router, type RoutePath } from './lib/router.svelte';

  let menuOpen = $state(false);
  let health = $state<HealthResponse | null>(null);
  let apiError = $state<string | null>(null);
  let taxonomy = $state<DomainTaxonomyEntry[]>([]);
  let directory = $state<PublicCreativeProfile[]>([]);
  let opportunities = $state<PublicOpportunity[]>([]);
  let selectedDomain = $state('');
  let searchText = $state('');

  const navItems: { path: RoutePath; label: string }[] = [
    { path: '/', label: 'Welcome' },
    { path: '/directory', label: 'Directory' },
    { path: '/opportunities', label: 'Opportunities' },
    { path: '/guidance', label: 'Support & guidance' },
    { path: '/access', label: 'Sign in / Register' },
  ];

  async function loadInitial() {
    try {
      const [h, tax, dir, opps] = await Promise.all([
        api.health(),
        api.taxonomy(),
        api.directory(),
        api.opportunities(),
      ]);
      health = h;
      taxonomy = tax;
      directory = dir;
      opportunities = opps;
      apiError = null;
    } catch {
      apiError = 'Rust API is not running yet (start PostgreSQL and `cargo run` in apps/api).';
    }
  }

  async function filterDirectory(event: SubmitEvent) {
    event.preventDefault();
    try {
      directory = await api.directory({ domain: selectedDomain, q: searchText });
      apiError = null;
    } catch {
      apiError = 'Unable to reach the Rust API to filter directory records.';
    }
  }

  function go(path: RoutePath, event?: MouseEvent) {
    event?.preventDefault();
    router.navigate(path);
    menuOpen = false;
  }

  onMount(() => {
    void loadInitial();
  });
</script>

<div class="app-shell" data-area="public">
  <a class="skip-link" href="#main-content">Skip to main content</a>

  <header class="site-header">
    <div class="container header-inner">
      <a class="brand" href="/" onclick={(e) => go('/', e)}>
        <img class="brand-logo" src="/junto-logo-512.png" alt="" width="32" height="32" />
        <span class="brand-name">JUNTO</span>
      </a>

      <button
        type="button"
        class="btn btn-secondary menu-toggle"
        aria-expanded={menuOpen}
        aria-controls="primary-nav"
        onclick={() => (menuOpen = !menuOpen)}
      >
        {menuOpen ? 'Close menu' : 'Menu'}
      </button>

      <nav id="primary-nav" aria-label="Primary" class={['site-nav', menuOpen && 'open']}>
        {#each navItems as item}
          <a
            href={item.path}
            class="nav-link"
            aria-current={router.current === item.path ? 'page' : undefined}
            onclick={(e) => go(item.path, e)}
          >
            {item.label}
          </a>
        {/each}
      </nav>
    </div>
  </header>

  <main id="main-content" class="container main-content" tabindex="-1">
    {#if apiError}
      <div class="notice notice-warn" role="status">
        <strong>Backend offline:</strong> {apiError}
      </div>
    {:else if health}
      <div class="notice notice-info" role="status">
        <strong>API connected:</strong> {health.service} ({health.database}) · {taxonomy.length} RA 11904 domains loaded.
      </div>
    {/if}

    {#if router.current === '/'}
      <section class="hero">
        <p class="eyebrow">Creative Connect Zamboanga · Svelte 5 + Rust Foundation</p>
        <h1>Community-assisted onboarding, directory, and opportunity referrals for Zamboanga creatives.</h1>
        <p class="lead">
          Register online or with a barangay/school coordinator — no online portfolio or business permit required.
          Keep your profile private and still receive verified council referrals.
        </p>
        <div class="actions">
          <a class="btn btn-primary" href="/directory" onclick={(e) => go('/directory', e)}>Browse directory</a>
          <a class="btn btn-secondary" href="/opportunities" onclick={(e) => go('/opportunities', e)}>View opportunities</a>
        </div>
      </section>
    {:else if router.current === '/directory'}
      <section class="stack">
        <h1>Creative directory</h1>
        <p class="muted">
          Only verified, opted-in, public-content-approved profiles appear here. Private contact details and internal
          records are excluded by construction in the Rust API.
        </p>

        <form class="card filter-row" onsubmit={filterDirectory}>
          <label>
            <span>Creative domain</span>
            <select bind:value={selectedDomain}>
              <option value="">All domains</option>
              {#each taxonomy as entry}
                <option value={entry.domain}>{entry.domain}</option>
              {/each}
            </select>
          </label>
          <label>
            <span>Search practice or name</span>
            <input type="search" bind:value={searchText} placeholder="e.g., illustration, gastronomy" />
          </label>
          <button type="submit" class="btn btn-primary">Filter</button>
        </form>

        {#if directory.length === 0}
          <div class="card">
            <p class="muted">No published creative profiles in PostgreSQL yet.</p>
          </div>
        {:else}
          <div class="grid">
            {#each directory as profile}
              <article class="card">
                <h2>{profile.displayName}</h2>
                <p>{profile.domain} · {profile.subsector}</p>
                <p>{profile.practice}</p>
                <p class="muted">General location: {profile.generalLocation}</p>
              </article>
            {/each}
          </div>
        {/if}
      </section>
    {:else if router.current === '/opportunities'}
      <section class="stack">
        <h1>Opportunities</h1>
        {#if opportunities.length === 0}
          <div class="card">
            <p class="muted">No published opportunities in PostgreSQL yet.</p>
          </div>
        {:else}
          <div class="grid">
            {#each opportunities as opp}
              <article class="card">
                <h2>{opp.title}</h2>
                <p>{opp.providerName} · {opp.cost}</p>
                <p>{opp.description}</p>
                <p class="muted">Deadline: {opp.deadlineDate} · Capacity: {opp.capacity}</p>
              </article>
            {/each}
          </div>
        {/if}
      </section>
    {:else if router.current === '/guidance'}
      <section class="stack">
        <h1>Support &amp; guidance</h1>
        <p class="muted">
          Council-curated guidance on formalization, IP protection, and support routes will migrate here in the next
          vertical slice (Feature 03).
        </p>
      </section>
    {:else if router.current === '/access'}
      <section class="stack">
        <h1>Sign in or register</h1>
        <p class="muted">
          Real HttpOnly session authentication, role/site authorization, and single-use assisted record claiming
          (`claim_tokens`) will be wired in the next vertical slice.
        </p>
      </section>
    {/if}
  </main>

  <footer class="site-footer">
    <div class="container">
      <p class="muted">JUNTO · Proposed Zamboanga City Creative Council service · Pilot-readiness refactor</p>
    </div>
  </footer>
</div>

<style>
  .header-inner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
    padding: 0.75rem 0;
  }

  .brand {
    display: inline-flex;
    align-items: center;
    gap: 0.6rem;
    text-decoration: none;
    color: inherit;
    font-weight: 800;
  }

  .site-nav {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .menu-toggle {
    display: none;
  }

  .main-content {
    padding-block: 1.5rem 3rem;
  }

  .filter-row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 1rem;
    align-items: end;
  }

  @media (max-width: 899px) {
    .menu-toggle {
      display: inline-flex;
    }

    .site-nav {
      display: none;
      width: 100%;
      flex-direction: column;
    }

    .site-nav.open {
      display: flex;
    }
  }
</style>
