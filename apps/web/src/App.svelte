<script lang="ts">
  import { onMount } from 'svelte';
  import {
    api,
    type DomainTaxonomyEntry,
    type HealthResponse,
    type PublicCreativeProfile,
    type PublicOpportunity,
    type UserRole,
  } from './lib/api';
  import { auth } from './lib/auth.svelte';
  import {
    areaForRole,
    canAccessRoute,
    router,
    routeTitle,
    type RoutePath,
  } from './lib/router.svelte';
  import AccessDenied from './components/AccessDenied.svelte';
  import AccessView from './views/AccessView.svelte';
  import RecoveryView from './views/RecoveryView.svelte';

  let menuOpen = $state(false);
  let signingOut = $state(false);
  let health = $state<HealthResponse | null>(null);
  let apiError = $state<string | null>(null);
  let taxonomy = $state<DomainTaxonomyEntry[]>([]);
  let directory = $state<PublicCreativeProfile[]>([]);
  let opportunities = $state<PublicOpportunity[]>([]);
  let selectedDomain = $state('');
  let searchText = $state('');
  let menuButtonEl = $state<HTMLButtonElement | null>(null);
  let headerEl = $state<HTMLElement | null>(null);

  function navItemsForRole(role: UserRole): { path: RoutePath; label: string }[] {
    switch (role) {
      case 'creative':
        return [
          { path: '/me', label: 'My home' },
          { path: '/directory', label: 'Directory' },
          { path: '/opportunities', label: 'Opportunities' },
          { path: '/guidance', label: 'Guidance' },
          { path: '/access', label: 'Account' },
        ];
      case 'coordinator':
        return [
          { path: '/coordinator', label: 'Workspace' },
          { path: '/directory', label: 'Directory' },
          { path: '/opportunities', label: 'Opportunities' },
          { path: '/access', label: 'Account' },
        ];
      case 'council':
        return [
          { path: '/council', label: 'Council overview' },
          { path: '/directory', label: 'Directory' },
          { path: '/opportunities', label: 'Opportunities' },
          { path: '/access', label: 'Account' },
        ];
      case 'guest':
        return [
          { path: '/', label: 'Welcome' },
          { path: '/directory', label: 'Directory' },
          { path: '/opportunities', label: 'Opportunities' },
          { path: '/guidance', label: 'Guidance' },
          { path: '/access', label: 'Join / Sign in' },
        ];
    }
  }

  const navItems = $derived(navItemsForRole(auth.role));
  const currentArea = $derived(areaForRole(auth.role));
  const routeAllowed = $derived(canAccessRoute(auth.role, router.current));

  function isNavActive(itemPath: RoutePath): boolean {
    if (itemPath === '/access') {
      return router.current === '/access' || router.current === '/access/recover';
    }
    return router.current === itemPath;
  }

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

  async function handleHeaderSignOut() {
    signingOut = true;
    try {
      await auth.logout();
      menuOpen = false;
      if (!canAccessRoute('guest', router.current)) {
        router.navigate('/access');
      }
    } finally {
      signingOut = false;
    }
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && menuOpen && headerEl?.contains(document.activeElement)) {
      menuOpen = false;
      menuButtonEl?.focus();
    }
  }

  $effect(() => {
    if (typeof document !== 'undefined') {
      document.title = routeTitle(router.current);
    }
  });

  onMount(() => {
    void auth.refresh();
    void loadInitial();
  });
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="app-shell" data-area={currentArea}>
  <a class="skip-link" href="#main-content">Skip to main content</a>

  <header class="site-header" bind:this={headerEl}>
    <div class="wordmark">
      <a href="/" onclick={(e) => go('/', e)}>
        <img class="brand-logo" src="/junto-logo-512.png" alt="" width="36" height="36" />
        <span>JUNTO</span>
      </a>
      <span>Proposed service concept for the Zamboanga City Creative Council — not an official council site</span>
    </div>

    <button
      type="button"
      class="menu-toggle"
      aria-expanded={menuOpen}
      aria-controls="primary-nav"
      bind:this={menuButtonEl}
      onclick={() => (menuOpen = !menuOpen)}
    >
      {menuOpen ? 'Close menu' : 'Menu'}
    </button>

    <nav id="primary-nav" aria-label="Primary" class={[menuOpen && 'is-open']}>
      <ul class="nav-list">
        {#each navItems as item (item.path)}
          <li>
            <a
              href={item.path}
              class={['nav-link', isNavActive(item.path) && 'is-active']}
              aria-current={isNavActive(item.path) ? 'page' : undefined}
              onclick={(e) => go(item.path, e)}
            >
              {item.label}
            </a>
          </li>
        {/each}
      </ul>
    </nav>

    <div class="persona persona-row">
      {#if auth.user}
        <span>{auth.user.displayName} ({auth.user.role})</span>
        <button
          type="button"
          class="btn-quiet signout-inline"
          disabled={signingOut}
          onclick={() => void handleHeaderSignOut()}
        >
          {signingOut ? 'Signing out…' : 'Sign out'}
        </button>
      {:else}
        <span>Viewing as Guest</span>
      {/if}
    </div>
  </header>

  <main id="main-content" tabindex="-1">
    {#if apiError}
      <div class="notice notice-warning" role="status">
        <strong>Backend offline:</strong> {apiError}
      </div>
    {:else if health}
      <div class="notice notice-info" role="status">
        <strong>API connected:</strong> {health.service} ({health.database}) · {taxonomy.length} RA 11904 domains loaded.
      </div>
    {/if}

    {#if !routeAllowed}
      <AccessDenied role={auth.role} path={router.current} onNavigate={go} />
    {:else if router.current === '/'}
      <header class="page-header">
        <p class="view-id">P01</p>
        <h1>Creative Connect Zamboanga</h1>
      </header>

      <div class="public-stack">
        <section class="welcome-panel">
          <p class="eyebrow">Community-assisted onboarding &amp; referrals</p>
          <h2>Connect Zamboanga creatives with council support and opportunities.</h2>
          <p>
            Register online or with a barangay/school coordinator — no online portfolio or business permit required.
            Keep your profile private and still receive verified council referrals.
          </p>
          <div class="action-row">
            <a class="btn btn-primary" href="/access" onclick={(e) => go('/access', e)}>
              Join or sign in
            </a>
            <a class="btn btn-secondary" href="/directory" onclick={(e) => go('/directory', e)}>
              Browse directory
            </a>
          </div>
          <img class="hero-logo" src="/junto-logo-512.png" alt="" width="260" height="260" />
        </section>

        <div class="public-grid">
          <article class="public-card">
            <h3>Creative directory</h3>
            <p>Browse verified creatives who have opted into public listing, filtered by RA 11904 creative domain.</p>
            <a href="/directory" onclick={(e) => go('/directory', e)}>Open directory</a>
          </article>
          <article class="public-card">
            <h3>Opportunities</h3>
            <p>Explore workshops, grants, exhibitions, and council-curated referrals with clear eligibility and dates.</p>
            <a href="/opportunities" onclick={(e) => go('/opportunities', e)}>View opportunities</a>
          </article>
          <article class="public-card">
            <h3>Support &amp; guidance</h3>
            <p>Plain-language notes on formalization, IP protection, and assisted registration routes.</p>
            <a href="/guidance" onclick={(e) => go('/guidance', e)}>Read guidance</a>
          </article>
        </div>
      </div>
    {:else if router.current === '/directory'}
      <section class="public-stack">
        <header class="page-header">
          <p class="view-id">P02</p>
          <h1>Creative directory</h1>
          <p class="lead">
            Only verified, opted-in, public-content-approved profiles appear here. Private contact details and internal
            records are excluded by construction in the Rust API.
          </p>
        </header>

        <form class="public-card filter-grid" onsubmit={filterDirectory}>
          <label class="field-inline" for="directory-domain">
            <span>Creative domain</span>
            <select id="directory-domain" bind:value={selectedDomain}>
              <option value="">All domains</option>
              {#each taxonomy as entry (entry.domain)}
                <option value={entry.domain}>{entry.domain}</option>
              {/each}
            </select>
          </label>
          <label class="field-inline" for="directory-search">
            <span>Search practice or name</span>
            <input
              id="directory-search"
              type="search"
              bind:value={searchText}
              placeholder="e.g., illustration, gastronomy"
            />
          </label>
          <button type="submit" class="btn btn-primary">Filter</button>
        </form>

        {#if directory.length === 0}
          <div class="public-card">
            <p class="muted">No published creative profiles in PostgreSQL yet.</p>
          </div>
        {:else}
          <ul class="card-list">
            {#each directory as profile (profile.id)}
              <li class="public-card">
                <h2>{profile.displayName}</h2>
                <p>{profile.domain} · {profile.subsector}</p>
                <p>{profile.practice}</p>
                <p class="muted">General location: {profile.generalLocation}</p>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {:else if router.current === '/opportunities'}
      <section class="public-stack">
        <header class="page-header">
          <p class="view-id">P04</p>
          <h1>Opportunities</h1>
          <p class="lead">Published council opportunities with clear eligibility, deadlines, and capacity.</p>
        </header>

        {#if opportunities.length === 0}
          <div class="public-card">
            <p class="muted">No published opportunities in PostgreSQL yet.</p>
          </div>
        {:else}
          <ul class="card-list">
            {#each opportunities as opp (opp.id)}
              <li class="public-card">
                <h2>{opp.title}</h2>
                <p>{opp.providerName} · {opp.cost}</p>
                <p>{opp.description}</p>
                <p class="muted">Deadline: {opp.deadlineDate} · Capacity: {opp.capacity}</p>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {:else if router.current === '/guidance'}
      <section class="public-stack">
        <header class="page-header">
          <p class="view-id">P06</p>
          <h1>Support &amp; guidance</h1>
          <p class="lead">
            Plain-language guidance on formalization, IP protection, and assisted registration — not legal advice, not a
            permit, and not certification.
          </p>
        </header>

        <article class="public-card">
          <h2>Guidance content</h2>
          <p class="muted">
            Council-curated guidance cards on formalization, IP protection, and support routes will migrate here in the
            next vertical slice.
          </p>
        </article>
      </section>
    {:else if router.current === '/access'}
      <AccessView onNavigate={go} />
    {:else if router.current === '/access/recover'}
      <RecoveryView onNavigate={go} />
    {:else if router.current === '/me'}
      <section class="public-stack">
        <header class="page-header">
          <p class="view-id">C01</p>
          <h1>My home</h1>
          <p class="lead">
            Welcome back, {auth.user?.displayName}. Your creative intake status, profile preferences, and referrals will
            appear here.
          </p>
        </header>

        <article class="public-card">
          <h2>Account ready</h2>
          <p>
            You are signed in as a verified creative account holder ({auth.user?.email}). Creative intake and referral
            workflows will be wired in the next vertical slice.
          </p>
          <div class="action-row">
            <a class="btn btn-secondary" href="/access" onclick={(e) => go('/access', e)}>Manage active sessions</a>
          </div>
        </article>
      </section>
    {:else if router.current === '/coordinator'}
      <section class="public-stack">
        <header class="page-header">
          <p class="view-id">F01</p>
          <h1>Coordinator workspace</h1>
          <p class="lead">
            Signed in as {auth.user?.displayName}{auth.user?.siteId ? ` · Site ${auth.user.siteId}` : ''}.
          </p>
        </header>

        <article class="public-card">
          <h2>Assigned site workspace</h2>
          <p>
            Assisted creative intake, offline queue sync, and follow-up relays scoped to your assigned site will be
            wired in the next vertical slice.
          </p>
          <div class="action-row">
            <a class="btn btn-secondary" href="/access" onclick={(e) => go('/access', e)}>Manage active sessions</a>
          </div>
        </article>
      </section>
    {:else if router.current === '/council'}
      <section class="public-stack">
        <header class="page-header">
          <p class="view-id">M01</p>
          <h1>Council overview</h1>
          <p class="lead">Signed in as {auth.user?.displayName} (Council administrator).</p>
        </header>

        <article class="public-card">
          <h2>Council operations</h2>
          <p>
            Application review queue, opportunity publishing, and referral tracking will be wired in the next vertical
            slice.
          </p>
          <div class="action-row">
            <a class="btn btn-secondary" href="/access" onclick={(e) => go('/access', e)}>Manage active sessions</a>
          </div>
        </article>
      </section>
    {/if}
  </main>

  <footer class="site-footer">
    <p>JUNTO · Proposed Zamboanga City Creative Council service · Pilot-readiness refactor</p>
  </footer>
</div>

<style>
  .persona-row {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .signout-inline {
    min-height: var(--tap-min);
    padding: 0 var(--space-2);
    font-size: var(--text-sm);
  }
</style>
