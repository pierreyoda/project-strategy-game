<script lang="ts">
  import Icon from "../../../shared/ui/Icon.svelte";
  const {
    centerLabel,
    onCenter,
    onZoom,
    atMin = false,
    atMax = false,
  }: {
    centerLabel: string;
    onCenter: () => void;
    onZoom: (direction: 1 | -1) => void;
    atMin?: boolean;
    atMax?: boolean;
  } = $props();
</script>

<div class="tools chamfer">
  <button disabled={atMax} aria-label="Zoom in" onclick={() => onZoom(1)}><Icon name="plus" size="lg" /></button>
  <button aria-label={centerLabel} title={centerLabel} onclick={onCenter}><Icon name="locate" size="lg" /></button>
  <button disabled={atMin} aria-label="Zoom out" onclick={() => onZoom(-1)}><Icon name="minus" size="lg" /></button>
</div>

<style>
  .tools {
    border-radius: 10px 0;
    overflow: hidden;
    background: var(--color-navy);
    color: var(--color-ivory);
    box-shadow: var(--shadow-overlay);
  }
  button {
    display: flex;
    padding: 11px;
    border-bottom: 1px solid var(--color-line);
    cursor: pointer;
  }
  button:hover {
    background: var(--color-surface-overlay);
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
