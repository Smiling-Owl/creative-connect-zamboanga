<script lang="ts">
  export type BadgeTone = 'info' | 'success' | 'warning' | 'danger' | 'neutral';

  interface Props {
    label: string;
    tone?: BadgeTone;
  }

  let { label, tone = 'neutral' }: Props = $props();
</script>

<span class={`badge badge-${tone}`}>{label}</span>
