<script lang="ts">
  import { formatChange, formatQuantity } from "../../resources";
  import type { GridMeta } from "../../session/protocol";
  import { balanceOf } from "../../state/grid";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import { balanceText } from "../grid/gridText";
  import GameToolbarFigure from "./GameToolbarFigure.svelte";

  type GameToolbarGridProps = {
    grid: GridMeta;
    concepts?: ConceptChain;
    /** Open the grid panel, or close it. */
    onclick?: () => void;
  };
  const { grid, concepts, onclick }: GameToolbarGridProps = $props();

  const balance = $derived(balanceOf(grid));
</script>

<!-- Electricity, which is not held: what is left of it once everything is served, and out of how much. -->
<GameToolbarFigure of="electricity" name="Electricity" color="var(--color-resource-electricity)" {concepts} {onclick}>
  <span class="sr-only">{balanceText(grid)}, {formatQuantity(grid.demand)} drawn of {formatQuantity(grid.supply)}</span>
  <span class:deficit={balance < 0} aria-hidden="true">{formatChange(balance)}</span>
  <span class="use" aria-hidden="true">{formatQuantity(grid.demand)}/{formatQuantity(grid.supply)}</span>
</GameToolbarFigure>

<style lang="postcss">
  @reference "../../../../index.css";

  .use {
    @apply text-sm text-fg-subtle;
  }
  .deficit {
    @apply text-danger;
  }
</style>
