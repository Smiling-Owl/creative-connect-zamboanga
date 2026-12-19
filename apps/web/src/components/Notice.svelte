<script lang="ts">
  import type { Snippet } from 'svelte';

  export type NoticeTone = 'info' | 'success' | 'warning' | 'danger' | 'neutral';

  interface Props {
    tone?: NoticeTone;
    title?: string;
    role?: 'status' | 'alert';
    children?: Snippet;
  }

  let { tone = 'info', title, role = 'status', children }: Props = $props();
</script>

<div class={`notice notice-${tone}`} {role} aria-live={role === 'status' ? 'polite' : undefined}>
  {#if title}
    <p class="notice-title">{title}</p>
  {/if}
  {#if children}
    {@render children()}
  {/if}
</div>
