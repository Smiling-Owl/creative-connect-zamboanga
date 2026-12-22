<script lang="ts">
  import { api, ApiClientError } from '../lib/api';
  import type { RoutePath } from '../lib/router.svelte';
  import Notice from '../components/Notice.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();

  let requestEmail = $state('');
  let requestBusy = $state(false);
  let requestMessage = $state<string | null>(null);
  let requestError = $state<string | null>(null);

  let confirmToken = $state('');
  let newPassword = $state('');
  let confirmBusy = $state(false);
  let confirmMessage = $state<string | null>(null);
  let confirmError = $state<string | null>(null);

  async function handleRequestReset(event: SubmitEvent) {
    event.preventDefault();
    requestError = null;
    requestMessage = null;

    const trimmed = requestEmail.trim();
    if (!trimmed || !trimmed.includes('@')) {
      requestError = 'Enter a valid email address.';
      return;
    }

    requestBusy = true;
    try {
      const resp = await api.requestPasswordReset(trimmed);
      requestMessage = resp.message;
    } catch (err) {
      requestError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to request a password reset right now.';
    } finally {
      requestBusy = false;
    }
  }

  async function handleConfirmReset(event: SubmitEvent) {
    event.preventDefault();
    confirmError = null;
    confirmMessage = null;

    if (!confirmToken.trim()) {
      confirmError = 'Enter the password reset token.';
      return;
    }
    if (newPassword.length < 8) {
      confirmError = 'Choose a new password with at least 8 characters.';
      return;
    }

    confirmBusy = true;
    try {
      const resp = await api.confirmPasswordReset({
        token: confirmToken.trim(),
        newPassword,
      });
      confirmToken = '';
      newPassword = '';
      confirmMessage = resp.message;
    } catch (err) {
      confirmError =
        err instanceof ApiClientError
          ? err.message
          : 'Unable to complete password reset right now.';
    } finally {
      confirmBusy = false;
    }
  }
</script>

<section class="public-stack" aria-labelledby="recovery-heading">
  <header class="page-header">
    <p class="view-id">A02</p>
    <h1 id="recovery-heading">Access recovery</h1>
    <p class="lead">
      Request a password reset, enter a reset token, or use verified council and coordinator assistance routes.
    </p>
  </header>

  <form class="public-card recovery-form" novalidate onsubmit={handleRequestReset}>
    <h2>Request password reset</h2>
    <p class="muted">
      Enter your registered email address. For privacy, the confirmation message is identical whether or not an account
      matches.
    </p>

    {#if requestMessage}
      <Notice tone="success" title={requestMessage} />
    {/if}
    {#if requestError}
      <Notice tone="danger" role="alert" title={requestError} />
    {/if}

    <label class="field-inline" for="recover-email">
      <span>Email address</span>
      <input
        id="recover-email"
        type="email"
        autocomplete="email"
        required
        bind:value={requestEmail}
      />
    </label>

    <div class="action-row">
      <button type="submit" class="btn btn-primary" disabled={requestBusy}>
        {requestBusy ? 'Requesting…' : 'Request password reset'}
      </button>
    </div>
  </form>

  <form class="public-card recovery-form" novalidate onsubmit={handleConfirmReset}>
    <h2>Complete password reset</h2>
    <p class="muted">
      Enter your one-time reset token and choose a new password. Completing a reset signs out all active sessions for
      safety.
    </p>

    {#if confirmMessage}
      <Notice tone="success" title={confirmMessage}>
        <div class="action-row">
          <a class="btn btn-secondary" href="/access" onclick={(e) => onNavigate('/access', e)}>
            Sign in with new password
          </a>
        </div>
      </Notice>
    {/if}
    {#if confirmError}
      <Notice tone="danger" role="alert" title={confirmError} />
    {/if}

    <label class="field-inline" for="recover-token">
      <span>Reset token</span>
      <input
        id="recover-token"
        type="text"
        autocomplete="one-time-code"
        required
        bind:value={confirmToken}
      />
    </label>

    <label class="field-inline" for="recover-new-password">
      <span>New password</span>
      <span id="recover-pw-hint" class="field-hint">Use at least 8 characters.</span>
      <input
        id="recover-new-password"
        type="password"
        autocomplete="new-password"
        required
        bind:value={newPassword}
        aria-describedby="recover-pw-hint"
      />
    </label>

    <div class="action-row">
      <button type="submit" class="btn btn-primary" disabled={confirmBusy}>
        {confirmBusy ? 'Updating password…' : 'Set new password'}
      </button>
    </div>
  </form>

  <article class="public-card">
    <h2>Assisted recovery via coordinator or council</h2>
    <p>
      If you do not have email access, or your assisted-record claim token has expired, visit your assigned barangay or
      school coordinator or contact the Zamboanga City Creative Council support desk with your reference number. Do not
      create a duplicate account.
    </p>
  </article>

  <article class="public-card">
    <h2>Signed in on a lost or shared device</h2>
    <p>
      Sign in on another trusted device and open
      <a href="/access" onclick={(e) => onNavigate('/access', e)}>Account access</a> to revoke that session immediately,
      or ask a council administrator to revoke all active device sessions for your account.
    </p>
  </article>

  <div class="action-row">
    <a class="btn btn-secondary" href="/access" onclick={(e) => onNavigate('/access', e)}>
      Back to account access
    </a>
    <a class="btn btn-secondary" href="/guidance" onclick={(e) => onNavigate('/guidance', e)}>
      Support &amp; guidance
    </a>
  </div>
</section>

<style>
  .recovery-form {
    display: grid;
    gap: var(--space-4);
  }
</style>
