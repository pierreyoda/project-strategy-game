<script lang="ts">
  import { type HeldResource, type ResourceStock, type StoredResource, netIncome } from "../../resources";
  import type { GridMeta, ResourceAmounts, ResourceChanges } from "../../session/protocol";
  import GridBreakdown from "../grid/GridBreakdown.svelte";
  import FigureBreakdown from "./FigureBreakdown.svelte";

  type ResourceBreakdownProps = {
    resource: HeldResource;
    stocks: Record<StoredResource, ResourceStock>;
    /** What stands for a stock of electricity, which has none. */
    grid: GridMeta;
    /** What the nation's outposts change of the turn, on a line of its own. */
    outposts?: ResourceChanges;
    /** What the nation's divisions take of the turn, likewise. */
    divisions?: ResourceAmounts;
  };
  const { resource, stocks, grid, outposts = {}, divisions = {} }: ResourceBreakdownProps = $props();

  const stock = $derived(resource === "electricity" ? null : stocks[resource]);
  const ofOutposts = $derived(outposts[resource] ?? 0);
  const ofDivisions = $derived(divisions[resource] ?? 0);
  const net = $derived(stock ? netIncome(stock) : 0);
  const inTurns = (turns: number): string => (turns === 0 ? "now" : `in ${turns} ${turns === 1 ? "turn" : "turns"}`);
  /** Where the stock is heading at this pace: out, or as much as there is room for. */
  const heading = $derived.by(() => {
    if (!stock) {
      return null;
    }
    if (net < 0) {
      return { label: "Runs out", figure: inTurns(Math.ceil(stock.quantity / -net)), warning: true };
    }
    const room = stock.limit === null ? null : Math.max(stock.limit - stock.quantity, 0);
    if (room === 0) {
      return { label: "Full", figure: inTurns(0), warning: true };
    }
    return room !== null && net > 0 ? { label: "Full", figure: inTurns(Math.ceil(room / net)), warning: false } : null;
  });
</script>

<!-- The figures of a resource's card: what the concept is stays in its summary, what is true of it now goes here. -->
<div class="my-[5px] h-px bg-line"></div>
{#if stock}
  <FigureBreakdown
    rows={[
      { label: "Produced", change: stock.income - Math.max(ofOutposts, 0) },
      { label: "Consumed", change: ofDivisions - stock.depletion - Math.min(ofOutposts, 0) },
      ...(ofOutposts === 0 ? [] : [{ label: "Outposts", change: ofOutposts }]),
      ...(ofDivisions === 0 ? [] : [{ label: "Divisions", change: -ofDivisions }]),
    ]}
    total={{ label: "Per turn", change: net }}
    note={heading}
  />
{:else}
  <GridBreakdown {grid} {outposts} />
{/if}
