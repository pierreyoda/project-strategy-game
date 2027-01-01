<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { formatQuantity } from "../../resources";

  const { name, count, onclick }: { name: string; count: number; onclick: () => void } = $props();
</script>

<button type="button" class="citytag" {onclick}>
  <Icon name="territory" size="sm" />{name} <span>{formatQuantity(count)}</span>
</button>

<style>
  .citytag {
    display: flex;
    align-items: center;
    gap: 7px;
    cursor: pointer;
    white-space: nowrap;
    background: var(--color-navy);
    color: var(--color-ivory);
    box-shadow: var(--shadow-overlay);
    padding: 3px 9px;
    border-bottom: 2px solid var(--color-amber);
    font: 700 16px/1.5 var(--font-display);
    text-transform: uppercase;
    transform: translateX(-50%);
  }
  .citytag span {
    color: var(--color-signal);
  }
  .citytag:hover {
    background: var(--color-surface-overlay);
  }
</style>
