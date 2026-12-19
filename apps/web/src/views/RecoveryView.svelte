<script lang="ts">
  import type { RoutePath } from '../lib/router.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();
</script>

<section class="public-stack" aria-labelledby="recovery-heading">
  <header class="page-header">
    <p class="view-id">A02</p>
    <h1 id="recovery-heading">Access recovery</h1>
    <p class="lead">
      How to regain access to your JUNTO account, replace an expired claim token, or secure a lost device.
    </p>
  </header>

  <div class="notice notice-info" role="status">
    <p class="notice-title">Assisted recovery is handled through verified council and coordinator routes</p>
    <p>
      To protect private creative records, JUNTO does not send automated password-reset links over unverified channels.
      Use the help route below that matches your situation.
    </p>
  </div>

  <article class="public-card">
    <h2>1. Forgotten password or locked-out account</h2>
    <p>
      Visit your assigned barangay or school coordinator, or contact the Zamboanga City Creative Council support desk
      with your reference number and display name. After confirming your identity, staff can help restore access to your
      existing record without creating a duplicate.
    </p>
  </article>

  <article class="public-card">
    <h2>2. Expired or lost assisted-record claim token</h2>
    <p>
      Claim tokens issued during coordinator-assisted intake are single-use and time-limited. If your token has expired,
      do not register a second account — ask your coordinator to issue a new claim token linked to your existing record,
      then enter it on the Claim assisted record tab.
    </p>
  </article>

  <article class="public-card">
    <h2>3. Signed in on a lost or shared device</h2>
    <p>
      If you left a session open on a shared computer or lost a phone, sign in on another trusted device and open
      <a href="/access" onclick={(e) => onNavigate('/access', e)}>Account access</a> to revoke that session immediately.
      If you cannot sign in on another device, ask a council administrator to revoke your active sessions for you.
    </p>
  </article>

  <div class="action-row">
    <a class="btn btn-primary" href="/access" onclick={(e) => onNavigate('/access', e)}>
      Back to account access
    </a>
    <a class="btn btn-secondary" href="/guidance" onclick={(e) => onNavigate('/guidance', e)}>
      Support &amp; guidance
    </a>
  </div>
</section>
