<script lang="ts">
  import { onMount, tick } from 'svelte';
  import {
    api,
    type DomainTaxonomyEntry,
    type HealthResponse,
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
  import AssistedRecordView from './views/AssistedRecordView.svelte';
  import CoordinatorWorkspaceView from './views/CoordinatorWorkspaceView.svelte';
  import CouncilAdminView from './views/CouncilAdminView.svelte';
  import CouncilGuidanceView from './views/CouncilGuidanceView.svelte';
  import CouncilQueueView from './views/CouncilQueueView.svelte';
  import CouncilRecordView from './views/CouncilRecordView.svelte';
  import CreativeHomeView from './views/CreativeHomeView.svelte';
  import CreativeProfileView from './views/CreativeProfileView.svelte';
  import CreativeReferralsView from './views/CreativeReferralsView.svelte';
  import DirectoryView from './views/DirectoryView.svelte';
  import GuidanceView from './views/GuidanceView.svelte';
  import IntakeReviewView from './views/IntakeReviewView.svelte';
  import IntakeView from './views/IntakeView.svelte';
  import OpportunitiesView from './views/OpportunitiesView.svelte';
  import OpportunityDetailView from './views/OpportunityDetailView.svelte';
  import OpportunityEditorView from './views/OpportunityEditorView.svelte';
  import OpportunityManagementView from './views/OpportunityManagementView.svelte';
  import PublicProfileView from './views/PublicProfileView.svelte';
  import RecoveryView from './views/RecoveryView.svelte';
  import ReferralTrackerView from './views/ReferralTrackerView.svelte';
  import WelcomeView from './views/WelcomeView.svelte';

  let menuOpen = $state(false);
  let signingOut = $state(false);
  let health = $state<HealthResponse | null>(null);
  let apiError = $state<string | null>(null);
  let taxonomy = $state<DomainTaxonomyEntry[]>([]);
  let menuButtonEl = $state<HTMLButtonElement | null>(null);
  let headerEl = $state<HTMLElement | null>(null);
  let mainEl = $state<HTMLElement | null>(null);

  function navItemsForRole(role: UserRole): { path: RoutePath; label: string }[] {
    switch (role) {
      case 'creative':
        return [
          { path: '/me', label: 'My status' },
          { path: '/opportunities', label: 'Opportunities' },
          { path: '/me/referrals', label: 'My referrals' },
          { path: '/me/profile', label: 'Profile' },
          { path: '/access', label: 'Account' },
        ];
      case 'coordinator':
        return [
          { path: '/coordinator', label: 'Workspace' },
          { path: '/apply', label: 'Add creative' },
          { path: '/directory', label: 'Directory' },
          { path: '/opportunities', label: 'Opportunities' },
          { path: '/access', label: 'Account' },
        ];
      case 'council':
        return [
          { path: '/council', label: 'Review queue' },
          { path: '/council/opportunities', label: 'Opportunities' },
          { path: '/council/guidance', label: 'Guidance CMS' },
          { path: '/council/admin', label: 'Sites & staff' },
          { path: '/directory', label: 'Directory' },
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
  const currentMatch = $derived(router.match);
  const routeAllowed = $derived(canAccessRoute(auth.role, router.current));

  function isNavActive(itemPath: RoutePath): boolean {
    if (itemPath === '/access') {
      return currentMatch.name === '/access' || currentMatch.name === '/access/recover';
    }
    if (itemPath === '/directory') {
      return currentMatch.name === '/directory' || currentMatch.name === '/directory/:id';
    }
    if (itemPath === '/opportunities') {
      return currentMatch.name === '/opportunities' || currentMatch.name === '/opportunities/:id';
    }
    if (itemPath === '/apply') {
      return currentMatch.name === '/apply' || currentMatch.name === '/apply/review';
    }
    if (itemPath === '/coordinator') {
      return (
        currentMatch.name === '/coordinator' || currentMatch.name === '/coordinator/records/:id'
      );
    }
    if (itemPath === '/council') {
      return (
        currentMatch.name === '/council' || currentMatch.name === '/council/applications/:id'
      );
    }
    if (itemPath === '/council/opportunities') {
      return (
        currentMatch.name === '/council/opportunities' ||
        currentMatch.name === '/council/opportunities/new' ||
        currentMatch.name === '/council/opportunities/:id/edit' ||
        currentMatch.name === '/council/referrals/:id'
      );
    }
    return currentMatch.name === itemPath;
  }

  async function loadInitial() {
    try {
      const [h, tax] = await Promise.all([api.health(), api.taxonomy()]);
      health = h;
      taxonomy = tax;
      apiError = null;
    } catch {
      apiError = 'Rust API is not running yet (start PostgreSQL and `cargo run` in apps/api).';
    }
  }

  async function go(path: RoutePath, event?: MouseEvent) {
    event?.preventDefault();
    router.navigate(path);
    menuOpen = false;
    await tick();
    mainEl?.focus();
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

  <main id="main-content" tabindex="-1" bind:this={mainEl}>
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
    {:else if currentMatch.name === '/'}
      <WelcomeView onNavigate={go} />
    {:else if currentMatch.name === '/directory'}
      <DirectoryView {taxonomy} onNavigate={go} />
    {:else if currentMatch.name === '/directory/:id' && currentMatch.params.id}
      <PublicProfileView profileId={currentMatch.params.id} onNavigate={go} />
    {:else if currentMatch.name === '/opportunities'}
      <OpportunitiesView onNavigate={go} />
    {:else if currentMatch.name === '/opportunities/:id' && currentMatch.params.id}
      <OpportunityDetailView opportunityId={currentMatch.params.id} onNavigate={go} />
    {:else if currentMatch.name === '/guidance'}
      <GuidanceView onNavigate={go} />
    {:else if currentMatch.name === '/access'}
      <AccessView onNavigate={go} />
    {:else if currentMatch.name === '/access/recover'}
      <RecoveryView onNavigate={go} />
    {:else if currentMatch.name === '/apply'}
      <IntakeView {taxonomy} onNavigate={go} />
    {:else if currentMatch.name === '/apply/review'}
      <IntakeReviewView onNavigate={go} />
    {:else if currentMatch.name === '/me'}
      <CreativeHomeView onNavigate={go} />
    {:else if currentMatch.name === '/me/profile'}
      <CreativeProfileView {taxonomy} onNavigate={go} />
    {:else if currentMatch.name === '/me/referrals'}
      <CreativeReferralsView onNavigate={go} />
    {:else if currentMatch.name === '/coordinator'}
      <CoordinatorWorkspaceView onNavigate={go} />
    {:else if currentMatch.name === '/coordinator/records/:id' && currentMatch.params.id}
      <AssistedRecordView recordId={currentMatch.params.id} {taxonomy} onNavigate={go} />
    {:else if currentMatch.name === '/council'}
      <CouncilQueueView onNavigate={go} />
    {:else if currentMatch.name === '/council/admin'}
      <CouncilAdminView onNavigate={go} />
    {:else if currentMatch.name === '/council/guidance'}
      <CouncilGuidanceView onNavigate={go} />
    {:else if currentMatch.name === '/council/applications/:id' && currentMatch.params.id}
      <CouncilRecordView recordId={currentMatch.params.id} onNavigate={go} />
    {:else if currentMatch.name === '/council/opportunities'}
      <OpportunityManagementView onNavigate={go} />
    {:else if currentMatch.name === '/council/opportunities/new'}
      <OpportunityEditorView onNavigate={go} />
    {:else if currentMatch.name === '/council/opportunities/:id/edit' && currentMatch.params.id}
      <OpportunityEditorView opportunityId={currentMatch.params.id} onNavigate={go} />
    {:else if currentMatch.name === '/council/referrals/:id' && currentMatch.params.id}
      <ReferralTrackerView opportunityId={currentMatch.params.id} onNavigate={go} />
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
