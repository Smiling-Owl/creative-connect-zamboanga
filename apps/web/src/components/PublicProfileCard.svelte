<script lang="ts">
  import type { PublicCreativeProfile } from '../lib/api';
  import Badge from './Badge.svelte';
  import Notice from './Notice.svelte';

  interface Props {
    profile: PublicCreativeProfile;
    showInquiryRoute?: boolean;
  }

  let { profile, showInquiryRoute = true }: Props = $props();

  function formatDate(iso: string): string {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return iso;
    return parsed.toLocaleDateString('en-PH', {
      year: 'numeric',
      month: 'long',
      day: 'numeric',
    });
  }
</script>

<article class="public-card profile-card" aria-labelledby={`profile-${profile.id}`}>
  <div class="profile-head">
    <div>
      <h2 id={`profile-${profile.id}`}>{profile.displayName}</h2>
      <p class="muted">{profile.domain} · {profile.subsector}</p>
    </div>
    <Badge label="Listed in directory" tone="success" />
  </div>

  <dl class="detail-list">
    <dt>Specific creative practice</dt>
    <dd>{profile.practice}</dd>

    <dt>General location</dt>
    <dd>{profile.generalLocation}</dd>

    <dt>Skills</dt>
    <dd>
      {#if profile.skills.length === 0}
        <span class="muted">No skills listed</span>
      {:else}
        <ul class="skill-list">
          {#each profile.skills as skill (skill)}
            <li><Badge label={skill} tone="neutral" /></li>
          {/each}
        </ul>
      {/if}
    </dd>

    <dt>Last updated</dt>
    <dd>{formatDate(profile.updatedAt)}</dd>
  </dl>

  <section aria-labelledby={`evidence-${profile.id}`}>
    <h3 id={`evidence-${profile.id}`}>Creator-approved work samples</h3>
    {#if profile.evidence.length === 0}
      <p class="muted">No public work samples attached.</p>
    {:else}
      <ul class="record-list">
        {#each profile.evidence as item (item.id)}
          <li>
            <div class="evidence-head">
              <strong>{item.label}</strong>
              <Badge label={item.kind} tone="info" />
            </div>
            <p class="muted">{item.summary}</p>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  {#if showInquiryRoute}
    <Notice tone="info" title="Ask the council about this creative">
      <p>
        Private contact details are never published in the directory. {profile.councilInquiryRoute}
      </p>
    </Notice>
  {/if}
</article>

<style>
  .profile-card {
    display: grid;
    gap: var(--space-4);
  }

  .profile-head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .profile-head h2 {
    margin-bottom: var(--space-1);
  }

  .profile-head p {
    margin: 0;
  }

  .skill-list {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .evidence-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-1);
  }
</style>
