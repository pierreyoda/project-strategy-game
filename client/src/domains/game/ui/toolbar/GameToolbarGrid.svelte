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
<GameToolbarFigure
  loss={balance < 0}
  of="electricity"
  name="Electricity"
  color="var(--color-resource-electricity)"
  {concepts}
  {onclick}
>
  <span class="sr-only">{balanceText(grid)}, {formatQuantity(grid.demand)} drawn of {formatQuantity(grid.supply)}</span>
  <span aria-hidden="true">{formatQuantity(grid.supply)} / {formatQuantity(grid.demand)}</span>
  <span
    class={["text-[15px] leading-none", balance < 0 ? "text-danger" : balance > 0 ? "text-success" : "text-fg-subtle"]}
    aria-hidden="true"
  >
    {formatChange(balance)}
  </span>
</GameToolbarFigure>
