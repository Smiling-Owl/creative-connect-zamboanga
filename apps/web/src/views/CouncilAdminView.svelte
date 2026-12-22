<script lang="ts">
  import { onMount } from 'svelte';
  import {
    api,
    ApiClientError,
    type SiteDto,
    type SiteKind,
    type StaffInviteResponse,
    type StaffListResponse,
    type StaffMemberDto,
    type StaffRole,
  } from '../lib/api';
  import { auth } from '../lib/auth.svelte';
  import type { RoutePath } from '../lib/router.svelte';
  import Badge from '../components/Badge.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  let sites = $state<SiteDto[]>([]);
  let staffData = $state<StaffListResponse>({ staff: [], pendingInvites: [] });
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let actionBusy = $state(false);
  let actionError = $state<string | null>(null);
  let actionSuccess = $state<string | null>(null);

  // Add site form
  let siteCode = $state('');
  let siteName = $state('');
  let siteKind = $state<SiteKind>('barangay_hall');

  // Invite staff form
  let inviteEmail = $state('');
  let inviteDisplayName = $state('');
  let inviteRole = $state<StaffRole>('coordinator');
  let inviteSiteId = $state('');
  let latestInvite = $state<StaffInviteResponse | null>(null);

  // Council inquiry contact route settings
  let inquiryRoute = $state('');
  let inquiryRouteUpdatedAt = $state<string | null>(null);
  let settingsBusy = $state(false);
  let settingsError = $state<string | null>(null);
  let settingsSuccess = $state<string | null>(null);

  const activeSites = $derived(sites.filter((s) => s.isActive));

  function formatTimestamp(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso;
    return parsed.toLocaleString('en-PH', {
      dateStyle: 'medium',
      timeStyle: 'short',
    });
  }

  async function loadAll() {
    loading = true;
    loadError = null;
    try {
      const [siteList, staffList, settings] = await Promise.all([
        api.councilSites(),
        api.councilStaff(),
        api.councilSettings(),
      ]);
      sites = siteList;
      staffData = staffList;
      inquiryRoute = settings.councilInquiryRoute;
      inquiryRouteUpdatedAt = settings.updatedAt;
      if (!inviteSiteId && siteList.length > 0) {
        const firstActive = siteList.find((s) => s.isActive);
        if (firstActive) inviteSiteId = firstActive.id;
      }
    } catch (err) {
      loadError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to load community hub sites and staff accounts.';
    } finally {
      loading = false;
    }
  }

  async function handleCreateSite(event: SubmitEvent) {
    event.preventDefault();
    actionError = null;
    actionSuccess = null;

    if (!siteCode.trim() || !siteName.trim()) {
      actionError = 'Enter both a site code and site name.';
      return;
    }

    actionBusy = true;
    try {
      const created = await api.createSite({
        code: siteCode.trim(),
        name: siteName.trim(),
        kind: siteKind,
      });
      siteCode = '';
      siteName = '';
      actionSuccess = `Created site "${created.name}" (${created.code}).`;
      await loadAll();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to create site right now.';
    } finally {
      actionBusy = false;
    }
  }

  async function handleToggleSite(site: SiteDto) {
    actionBusy = true;
    actionError = null;
    actionSuccess = null;
    try {
      const updated = await api.updateSite(site.id, { isActive: !site.isActive });
      actionSuccess = `${updated.name} marked as ${updated.isActive ? 'active' : 'inactive'}.`;
      await loadAll();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to update site status.';
    } finally {
      actionBusy = false;
    }
  }

  async function handleInviteStaff(event: SubmitEvent) {
    event.preventDefault();
    actionError = null;
    actionSuccess = null;
    latestInvite = null;

    if (!inviteEmail.trim() || !inviteDisplayName.trim()) {
      actionError = 'Enter an email address and display name for the staff invitation.';
      return;
    }
    if (inviteRole === 'coordinator' && !inviteSiteId) {
      actionError = 'Choose an assigned community hub site for a coordinator.';
      return;
    }

    actionBusy = true;
    try {
      const resp = await api.inviteStaff({
        email: inviteEmail.trim(),
        displayName: inviteDisplayName.trim(),
        role: inviteRole,
        ...(inviteRole === 'coordinator' ? { siteId: inviteSiteId } : {}),
      });
      latestInvite = resp;
      inviteEmail = '';
      inviteDisplayName = '';
      actionSuccess = `Staff invitation created for ${resp.email}.`;
      await loadAll();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to issue staff invitation.';
    } finally {
      actionBusy = false;
    }
  }

  async function handleToggleStaffActive(member: StaffMemberDto) {
    actionBusy = true;
    actionError = null;
    actionSuccess = null;
    try {
      const updated = await api.updateStaff(member.id, { isActive: !member.isActive });
      actionSuccess = updated.isActive
        ? `Reactivated ${updated.displayName}.`
        : `Deactivated ${updated.displayName} and revoked all active sessions.`;
      await loadAll();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to update staff account.';
    } finally {
      actionBusy = false;
    }
  }

  async function handleRevokeSessions(member: StaffMemberDto) {
    actionBusy = true;
    actionError = null;
    actionSuccess = null;
    try {
      const resp = await api.revokeStaffSessions(member.id);
      actionSuccess = `Revoked ${resp.revokedCount} active ${resp.revokedCount === 1 ? 'session' : 'sessions'} for ${member.displayName}.`;
      await loadAll();
    } catch (err) {
      actionError =
        err instanceof ApiClientError ? err.message : 'Unable to revoke staff sessions.';
    } finally {
      actionBusy = false;
    }
  }

  async function handleSaveSettings(event: SubmitEvent) {
    event.preventDefault();
    settingsError = null;
    settingsSuccess = null;

    const trimmed = inquiryRoute.trim();
    if (!trimmed) {
      settingsError = 'Enter the official council inquiry contact route.';
      return;
    }
    if (trimmed.length > 300) {
      settingsError = 'Keep the council inquiry contact route at 300 characters or fewer.';
      return;
    }

    settingsBusy = true;
    try {
      const updated = await api.updateCouncilSettings(trimmed);
      inquiryRoute = updated.councilInquiryRoute;
      inquiryRouteUpdatedAt = updated.updatedAt;
      settingsSuccess =
        'Updated official council inquiry contact route for all public directory profiles.';
    } catch (err) {
      settingsError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to update council inquiry contact route right now.';
    } finally {
      settingsBusy = false;
    }
  }

  onMount(() => {
    void loadAll();
  });
</script>

<section class="public-stack" aria-labelledby="admin-heading">
  <header class="page-header">
    <p class="view-id">M06</p>
    <h1 id="admin-heading">Community hub sites &amp; staff</h1>
    <p class="lead">
      Manage barangay/school hub sites, invite coordinators and council staff, and revoke lost-device sessions.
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
  {#if loadError}
    <Notice tone="danger" role="alert" title="Could not load admin data">
      <p>{loadError}</p>
    </Notice>
  {/if}

  {#if loading}
    <div class="public-card">
      <LoadingSkeleton lines={4} label="Loading sites and staff roster…" />
    </div>
  {:else}
    <form class="public-card admin-section" novalidate onsubmit={handleSaveSettings}>
      <div>
        <h2>Official council inquiry contact route</h2>
        <p class="muted">
          This text is shown on every public directory profile (P03) so studios, partners, and organizers know how to
          contact the council without exposing creatives' private contact details.
        </p>
      </div>

      {#if settingsSuccess}
        <Notice tone="success" title={settingsSuccess} />
      {/if}
      {#if settingsError}
        <Notice tone="danger" role="alert" title="Could not save contact route">
          <p>{settingsError}</p>
        </Notice>
      {/if}

      <label class="field-inline" for="council-inquiry-route">
        <span>Public inquiry contact route</span>
        <span id="council-inquiry-route-hint" class="field-hint">
          Maximum 300 characters. Example: email desk, barangay office hours, or official council phone line.
        </span>
        <input
          id="council-inquiry-route"
          type="text"
          maxlength="300"
          required
          bind:value={inquiryRoute}
          aria-describedby="council-inquiry-route-hint"
        />
      </label>

      {#if inquiryRouteUpdatedAt}
        <p class="muted">Last updated: {formatTimestamp(inquiryRouteUpdatedAt)}</p>
      {/if}

      <div class="action-row">
        <button type="submit" class="btn btn-primary" disabled={settingsBusy}>
          {settingsBusy ? 'Saving…' : 'Save contact route'}
        </button>
      </div>
    </form>

    <section class="public-card admin-section" aria-labelledby="sites-heading">
      <h2 id="sites-heading">Community hub sites ({sites.length})</h2>
      {#if sites.length === 0}
        <EmptyState
          title="No community hub sites configured yet."
          body="Add a barangay hall, school, or council office site below to assign coordinators."
        />
      {:else}
        <ul class="record-list">
          {#each sites as site (site.id)}
            <li class="admin-row">
              <div>
                <div class="row-title">
                  <strong>{site.name}</strong>
                  <Badge
                    label={site.isActive ? 'Active' : 'Inactive'}
                    tone={site.isActive ? 'success' : 'neutral'}
                  />
                </div>
                <p class="muted">
                  Code: <code>{site.code}</code> · Kind: {site.kind.replace(/_/g, ' ')}
                </p>
              </div>
              <button
                type="button"
                class="btn btn-secondary"
                disabled={actionBusy}
                onclick={() => void handleToggleSite(site)}
              >
                {site.isActive ? 'Deactivate site' : 'Activate site'}
              </button>
            </li>
          {/each}
        </ul>
      {/if}

      <form class="sub-form" novalidate onsubmit={handleCreateSite}>
        <h3>Add new community hub site</h3>
        <div class="filter-grid">
          <label class="field-inline" for="site-code">
            <span>Site code</span>
            <input
              id="site-code"
              type="text"
              required
              placeholder="e.g., SITE-C"
              bind:value={siteCode}
            />
          </label>
          <label class="field-inline" for="site-name">
            <span>Site name</span>
            <input
              id="site-name"
              type="text"
              required
              placeholder="e.g., Demo Site C — Barangay Hall (fictional)"
              bind:value={siteName}
            />
          </label>
          <label class="field-inline" for="site-kind">
            <span>Site type</span>
            <select id="site-kind" bind:value={siteKind}>
              <option value="barangay_hall">Barangay hall</option>
              <option value="school">School</option>
              <option value="council_office">Council office</option>
            </select>
          </label>
        </div>
        <div class="action-row">
          <button type="submit" class="btn btn-primary" disabled={actionBusy}>
            Add site
          </button>
        </div>
      </form>
    </section>

    <section class="public-card admin-section" aria-labelledby="staff-heading">
      <h2 id="staff-heading">Staff &amp; device sessions ({staffData.staff.length})</h2>
      <p class="muted">
        Deactivating a staff account or revoking sessions immediately signs out any lost or shared field device.
      </p>

      <form class="sub-form" novalidate onsubmit={handleInviteStaff}>
        <h3>Invite staff member</h3>
        <div class="filter-grid">
          <label class="field-inline" for="invite-email">
            <span>Email address</span>
            <input
              id="invite-email"
              type="email"
              required
              placeholder="e.g., coord-c@demo.invalid"
              bind:value={inviteEmail}
            />
          </label>
          <label class="field-inline" for="invite-display-name">
            <span>Display name</span>
            <input
              id="invite-display-name"
              type="text"
              required
              placeholder="e.g., Demo Coordinator (fictional)"
              bind:value={inviteDisplayName}
            />
          </label>
          <label class="field-inline" for="invite-role">
            <span>Role</span>
            <select id="invite-role" bind:value={inviteRole}>
              <option value="coordinator">Coordinator (site-scoped)</option>
              <option value="council">Council administrator</option>
            </select>
          </label>
          {#if inviteRole === 'coordinator'}
            <label class="field-inline" for="invite-site">
              <span>Assigned hub site</span>
              <select id="invite-site" required bind:value={inviteSiteId}>
                <option value="">Select an active site</option>
                {#each activeSites as site (site.id)}
                  <option value={site.id}>{site.name}</option>
                {/each}
              </select>
            </label>
          {/if}
        </div>
        <div class="action-row">
          <button type="submit" class="btn btn-primary" disabled={actionBusy}>
            Send staff invite
          </button>
        </div>
      </form>

      {#if latestInvite}
        <Notice tone="success" title="One-time staff invite token ready">
          <p>
            <strong>Token:</strong> <code>{latestInvite.token}</code>
          </p>
          <p class="muted">
            For {latestInvite.email} ({latestInvite.role}) · Expires {formatTimestamp(latestInvite.expiresAt)}. Share
            this token securely so the staff member can accept it on the Staff invite tab.
          </p>
        </Notice>
      {/if}

      {#if staffData.pendingInvites.length > 0}
        <div class="sub-form">
          <h3>Pending invitations ({staffData.pendingInvites.length})</h3>
          <ul class="record-list">
            {#each staffData.pendingInvites as inv (inv.id)}
              <li>
                <strong>{inv.displayName}</strong> ({inv.email}) · {inv.role}
                {inv.siteName ? ` · ${inv.siteName}` : ''}
                <p class="muted">Expires: {formatTimestamp(inv.expiresAt)}</p>
              </li>
            {/each}
          </ul>
        </div>
      {/if}

      <div class="sub-form">
        <h3>Active &amp; deactivated staff</h3>
        <ul class="record-list">
          {#each staffData.staff as member (member.id)}
            <li class="admin-row">
              <div>
                <div class="row-title">
                  <strong>{member.displayName}</strong>
                  <Badge label={member.role} tone="info" />
                  <Badge
                    label={member.isActive ? 'Active' : 'Deactivated'}
                    tone={member.isActive ? 'success' : 'danger'}
                  />
                </div>
                <p class="muted">
                  {member.email}
                  {member.siteName ? ` · ${member.siteName}` : ''} · Active sessions:
                  {member.activeSessionCount}
                </p>
              </div>
              <div class="action-row">
                <button
                  type="button"
                  class="btn btn-secondary"
                  disabled={actionBusy || member.activeSessionCount === 0}
                  onclick={() => void handleRevokeSessions(member)}
                >
                  Revoke all device sessions
                </button>
                <button
                  type="button"
                  class="btn btn-secondary"
                  disabled={actionBusy || member.id === auth.user?.id}
                  onclick={() => void handleToggleStaffActive(member)}
                >
                  {member.isActive ? 'Deactivate' : 'Reactivate'}
                </button>
              </div>
            </li>
          {/each}
        </ul>
      </div>
    </section>
  {/if}
</section>

<style>
  .admin-section,
  .sub-form {
    display: grid;
    gap: var(--space-3);
  }

  .sub-form {
    padding-top: var(--space-3);
    border-top: 1px solid var(--color-divider);
  }

  .admin-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .row-title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }
</style>
