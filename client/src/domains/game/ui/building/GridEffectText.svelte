<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { GridEffect } from "../../state/grid";
  import { effectText } from "../grid/gridText";

  type GridEffectTextProps = {
    effect: GridEffect | undefined;
    /** When it takes effect: "once built". */
    when?: string;
  };
  const { effect, when }: GridEffectTextProps = $props();
</script>

<!-- What an order does to the nation's electricity, before it is given. Nothing when it changes none. -->
{#if effect}
  <span class="inline-flex items-center gap-1 text-xs whitespace-nowrap text-fg-subtle tabular-nums">
    <Icon name="electricity" size="xs" label="Electricity" style="color: var(--color-resource-electricity)" />
    <span class:text-danger={effect.to < 0}>{effectText(effect)}</span>
    {when}
  </span>
{/if}
