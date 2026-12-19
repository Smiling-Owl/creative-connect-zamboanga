<script lang="ts">
  import type { UserRole } from '../lib/api';
  import { defaultRouteForRole, type RoutePath } from '../lib/router.svelte';

  interface Props {
    role: UserRole;
    path: RoutePath;
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { role, path, onNavigate }: Props = $props();

  const workspacePath = $derived(defaultRouteForRole(role));

  function roleLabel(value: UserRole): string {
    switch (value) {
      case 'guest':
        return 'Guest (not signed in)';
      case 'creative':
        return 'Creative';
      case 'coordinator':
        return 'Coordinator';
      case 'council':
        return 'Council administrator';
    }
  }

  function workspaceLabel(value: UserRole): string {
    switch (value) {
      case 'creative':
        return 'Go to my home';
      case 'coordinator':
        return 'Go to coordinator workspace';
      case 'council':
        return 'Go to council overview';
      case 'guest':
        return 'Return to welcome';
    }
  }
</script>

<section class="public-stack" aria-labelledby="access-denied-heading">
  <header class="page-header">
    <p class="view-id">Access boundary</p>
    <h1 id="access-denied-heading">This page is not available for your current role</h1>
    <p class="lead">
      Each JUNTO workspace is restricted by role so private records and council decisions stay protected.
    </p>
  </header>

  <div class="notice notice-warning" role="status">
    <p class="notice-title">Restricted route: {path}</p>
    {#if role === 'guest'}
      <p>
        You are currently browsing as a guest. Sign in with an account that has permission to open this workspace, or
        return to the public pages.
      </p>
    {:else}
      <p>
        You are signed in as <strong>{roleLabel(role)}</strong>, which does not include access to <code>{path}</code>.
        Open your assigned workspace or switch accounts if you have a different role.
      </p>
    {/if}
  </div>

  <div class="public-card">
    <h2>What you can do next</h2>
    <div class="action-row">
      {#if role === 'guest'}
        <a class="btn btn-primary" href="/access" onclick={(e) => onNavigate('/access', e)}>
          Sign in or register
        </a>
        <a class="btn btn-secondary" href="/" onclick={(e) => onNavigate('/', e)}>
          Return to welcome
        </a>
      {:else}
        <a class="btn btn-primary" href={workspacePath} onclick={(e) => onNavigate(workspacePath, e)}>
          {workspaceLabel(role)}
        </a>
        <a class="btn btn-secondary" href="/access" onclick={(e) => onNavigate('/access', e)}>
          Account &amp; sessions
        </a>
        <a class="btn btn-secondary" href="/" onclick={(e) => onNavigate('/', e)}>
          Return to welcome
        </a>
      {/if}
    </div>
  </div>
</section>
