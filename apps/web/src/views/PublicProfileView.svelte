<script lang="ts">
  import { api, ApiClientError, type PublicCreativeProfile } from '../lib/api';
  import type { RoutePath } from '../lib/router.svelte';
  import LoadingSkeleton from '../components/LoadingSkeleton.svelte';
  import Notice from '../components/Notice.svelte';
  import PublicProfileCard from '../components/PublicProfileCard.svelte';

  interface Props {
    profileId: string;
    onNavigate: (path: RoutePath, event?: MouseEvent) => void;
  }

  let { profileId, onNavigate }: Props = $props();

  let profile = $state<PublicCreativeProfile | null>(null);
  let loading = $state(true);
  let notFound = $state(false);
  let errorMessage = $state<string | null>(null);

  async function loadProfile(id: string) {
    loading = true;
    notFound = false;
    errorMessage = null;
    profile = null;
    try {
      profile = await api.directoryProfile(id);
    } catch (err) {
      if (err instanceof ApiClientError && err.status === 404) {
        notFound = true;
      } else {
        errorMessage =
          err instanceof ApiClientError
            ? err.message
            : 'Unable to load this creative profile right now.';
      }
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    void loadProfile(profileId);
  });
</script>

<section class="public-stack" aria-labelledby="public-profile-heading">
  <header class="page-header">
    <p class="view-id">P03</p>
    <h1 id="public-profile-heading">
      {profile ? profile.displayName : 'Public creative profile'}
    </h1>
    <p class="lead">
      Allow-listed public profile view. Private contact details and internal review records are never exposed.
    </p>
  </header>

  <div class="action-row">
    <a class="btn btn-secondary" href="/directory" onclick={(e) => onNavigate('/directory', e)}>
      Back to directory
    </a>
  </div>

  {#if loading}
    <LoadingSkeleton lines={4} label="Loading public creative profile…" />
  {:else if notFound}
    <Notice tone="warning" title="Profile not available in the public directory">
      <p>
        This creative record either does not exist, is not yet verified, or is set to private by the creative. Private
        profiles are never displayed publicly.
      </p>
    </Notice>
  {:else if errorMessage}
    <Notice tone="danger" role="alert" title="Could not load profile">
      <p>{errorMessage}</p>
    </Notice>
  {:else if profile}
    <PublicProfileCard {profile} />
  {/if}
</section>
