<script lang="ts">
  import type { RoutePath } from '../lib/router.svelte';

  interface Props {
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { onNavigate }: Props = $props();
</script>

<header class="page-header">
  <p class="view-id">P01</p>
  <h1>Creative Connect Zamboanga</h1>
</header>

<div class="public-stack">
  <section class="welcome-panel" aria-labelledby="welcome-hero-heading">
    <p class="eyebrow">Community-assisted onboarding &amp; referrals</p>
    <h2 id="welcome-hero-heading">Connect Zamboanga creatives with council support and opportunities.</h2>
    <p>
      Register online or with a barangay or school coordinator — no online portfolio or business permit required. Keep
      your profile private and still receive verified council referrals.
    </p>
    <div class="action-row">
      <a class="btn btn-primary" href="/access" onclick={(e) => onNavigate('/access', e)}>
        Join or sign in
      </a>
      <a class="btn btn-secondary" href="/directory" onclick={(e) => onNavigate('/directory', e)}>
        Browse directory
      </a>
    </div>

    <svg
      class="hero-sail"
      viewBox="0 0 220 200"
      aria-hidden="true"
      focusable="false"
    >
      <polygon points="30,180 110,20 110,180" fill="var(--vinta-orange)" opacity="0.92" />
      <polygon points="114,180 114,44 196,180" fill="var(--vinta-yellow)" opacity="0.95" />
      <polygon points="62,180 132,68 152,180" fill="var(--vinta-green)" opacity="0.88" />
      <polygon points="12,180 86,88 94,180" fill="var(--vinta-blue)" opacity="0.9" />
    </svg>
  </section>

  <div class="entry-tiles" aria-label="Public entry points">
    <article class="entry-tile">
      <div>
        <h3>Creative directory</h3>
        <p>
          Explore verified Zamboanga creatives who opted into public listing, filtered by RA 11904 creative domain and
          skill.
        </p>
      </div>
      <a href="/directory" onclick={(e) => onNavigate('/directory', e)}>Open directory →</a>
    </article>

    <article class="entry-tile">
      <div>
        <h3>Opportunities</h3>
        <p>
          Browse council-curated workshops, exhibitions, grants, and referrals with clear eligibility and dates.
        </p>
      </div>
      <a href="/opportunities" onclick={(e) => onNavigate('/opportunities', e)}>View opportunities →</a>
    </article>

    <article class="entry-tile">
      <div>
        <h3>Support &amp; guidance</h3>
        <p>
          Plain-language notes on formalization, IP protection, and how to join with help from a local coordinator.
        </p>
      </div>
      <a href="/guidance" onclick={(e) => onNavigate('/guidance', e)}>Read guidance →</a>
    </article>

    <article class="entry-tile">
      <div>
        <h3>Register or sign in</h3>
        <p>
          Create an account, sign in to check your status, or claim an assisted record started at a hub site.
        </p>
      </div>
      <a href="/access" onclick={(e) => onNavigate('/access', e)}>Account access →</a>
    </article>
  </div>

  <article class="public-card" aria-labelledby="limits-heading">
    <h2 id="limits-heading">How joining works — and honest limits</h2>
    <ul class="limits-list">
      <li>
        <strong>No portfolio or permit required:</strong> You can register online or through a barangay/school
        coordinator using simple work samples or descriptions.
      </li>
      <li>
        <strong>Private by default:</strong> Public directory listing is optional and separate from council
        verification. Private records can still receive opportunity referrals.
      </li>
      <li>
        <strong>Clear boundaries:</strong> JUNTO is not a business permit, not a government certification, and does not
        guarantee paid work or funding.
      </li>
    </ul>
    <div class="action-row">
      <a class="btn btn-secondary" href="/access" onclick={(e) => onNavigate('/access', e)}>
        Sign in or claim an assisted record
      </a>
      <a class="btn-quiet" href="/guidance" onclick={(e) => onNavigate('/guidance', e)}>
        Ask how assisted registration works
      </a>
    </div>
  </article>
</div>

<style>
  .limits-list {
    margin: 0 0 var(--space-4);
    padding-left: 1.25rem;
    display: grid;
    gap: var(--space-2);
  }
</style>
