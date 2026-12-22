<script lang="ts">
  interface Props {
    lines?: number;
    label?: string;
  }

  let { lines = 3, label = 'Loading…' }: Props = $props();

  const widths = ['62%', '94%', '82%', '74%', '88%'];
  const rowIndices = $derived(Array.from({ length: Math.max(1, lines) }, (_, idx) => idx));
</script>

<div class="public-card skeleton-card" role="status" aria-live="polite">
  <span class="sr-only">{label}</span>
  {#each rowIndices as idx (idx)}
    <div
      class="skeleton-line"
      aria-hidden="true"
      style={`width: ${widths[idx % widths.length]};`}
    ></div>
  {/each}
</div>
