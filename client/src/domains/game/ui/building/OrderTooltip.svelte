<script lang="ts">
  import { type Snippet, tick } from "svelte";

  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import type { ResourceAmounts } from "../../session/protocol";
  import type { Lock } from "../../state/research";
  import type { Shortfall } from "../../state/stocks";
  import LockedOrder from "../research/LockedOrder.svelte";
  import Shortfalls from "./Shortfalls.svelte";

  type OrderTooltipProps = {
    /** Why the order cannot be given, which comes before what it costs; `null` lets it be. */
    unavailable?: string | null;
    /** What the nation has to learn first, which comes before what it costs too. */
    lock?: Lock;
    /** What the nation's stocks lack to pay for it. */
    lacking?: readonly Shortfall[];
    cost?: ResourceAmounts;
    class?: string;
    /** The button giving the order, greyed when it cannot be. */
    children: Snippet<[greyed: boolean]>;
  };
  const { unavailable = null, lock, lacking = [], cost = {}, class: className, children }: OrderTooltipProps = $props();

  let tooltip: Tooltip;
  const greyed = $derived(unavailable !== null || lock !== undefined || lacking.length > 0);

  /** Once what was missing is bought or on its way, the order is what there is to go back to. */
  const back = async () => {
    await tick();
    tooltip.focusDescribed();
  };
</script>

{#snippet shortfalls()}<Shortfalls {lacking} {cost} onPaidFor={back} />{/snippet}
{#snippet locked()}{#if lock}<LockedOrder {lock} onQueued={back} />{/if}{/snippet}

<!-- Around the button of an order: why it is greyed, and what research or the market can do about it. -->
<Tooltip
  bind:this={tooltip}
  class={className}
  content={unavailable ?? (lock ? locked : lacking.length > 0 ? shortfalls : undefined)}
  interactive
  focusable={greyed}
>
  {@render children(greyed)}
</Tooltip>
