<script lang="ts">
  import { type Resource, type ResourceStock, type StoredResource, netIncome } from "../../resources";
  import type { GridMeta, ResourceChanges } from "../../session/protocol";
  import GridBreakdown from "../grid/GridBreakdown.svelte";
  import FigureBreakdown from "./FigureBreakdown.svelte";

  type ResourceBreakdownProps = {
    resource: Resource;
    stocks: Record<StoredResource, ResourceStock>;
    /** What stands for a stock of electricity, which has none. */
    grid: GridMeta;
    /** What the nation's outposts change of the turn, on a line of its own. */
    outposts?: ResourceChanges;
  };
  const { resource, stocks, grid, outposts = {} }: ResourceBreakdownProps = $props();

  const stock = $derived(resource === "electricity" ? null : stocks[resource]);
  const ofOutposts = $derived(outposts[resource] ?? 0);
  const net = $derived(stock ? netIncome(stock) : 0);
  /** Turns before the stock runs out at this pace, `0` when it already has. */
  const turnsLeft = $derived(stock && net < 0 ? Math.ceil(stock.quantity / -net) : null);
</script>

<!-- The figures of a resource's card: what the concept is stays in its summary, what is true of it now goes here. -->
<div class="my-2 h-px bg-line"></div>
{#if stock}
  <FigureBreakdown
    rows={[
      { label: "Produced", change: stock.income - Math.max(ofOutposts, 0) },
      { label: "Consumed", change: -stock.depletion - Math.min(ofOutposts, 0) },
      ...(ofOutposts === 0 ? [] : [{ label: "Outposts", change: ofOutposts }]),
    ]}
    total={{ label: "Per turn", change: net }}
    note={turnsLeft === null
      ? null
      : {
          label: "Runs out",
          figure: turnsLeft === 0 ? "now" : `in ${turnsLeft} turn${turnsLeft === 1 ? "" : "s"}`,
          warning: true,
        }}
  />
{:else}
  <GridBreakdown {grid} {outposts} />
{/if}
