<script lang="ts">
  import { formatChange } from "../../resources";
  import type { GridMeta, ResourceChanges } from "../../session/protocol";
  import { balanceOf } from "../../state/grid";
  import FigureBreakdown from "../concepts/FigureBreakdown.svelte";

  type GridBreakdownProps = {
    grid: GridMeta;
    /** What the nation's outposts change of the turn, on a line of its own. */
    outposts?: ResourceChanges;
  };
  const { grid, outposts = {} }: GridBreakdownProps = $props();

  const drawn = $derived(outposts.electricity ?? 0);

  const balance = $derived(balanceOf(grid));
  /** The balance once the works under way are finished: worth a warning when they leave the grid short. */
  const later = $derived(balance + grid.coming);
</script>

<!-- A nation's electricity next turn: what is made, what is asked for, and what that leaves. -->
<FigureBreakdown
  rows={[
    { label: "Supply", change: grid.supply - Math.max(drawn, 0) },
    { label: "Settlements", change: -grid.settlements },
    { label: "Buildings", change: grid.settlements - grid.demand - Math.min(drawn, 0) },
    ...(drawn === 0 ? [] : [{ label: "Outposts", change: drawn }]),
  ]}
  total={{ label: "Balance", change: balance }}
  note={grid.coming === 0 ? null : { label: "Once works finish", figure: formatChange(later), warning: later < 0 }}
/>
