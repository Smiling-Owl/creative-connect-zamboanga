<script lang="ts">
  interface Props {
    title: string;
    body: string;
    actionLabel?: string;
    onAction?: () => void;
  }

  let { title, body, actionLabel, onAction }: Props = $props();
</script>

<div class="public-card empty-state">
  <h2>{title}</h2>
  <p class="muted">{body}</p>
  {#if actionLabel && onAction}
    <div class="action-row">
      <button type="button" class="btn btn-secondary" onclick={onAction}>
        {actionLabel}
      </button>
    </div>
  {/if}
</div>
