<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import { RESOURCE_NAMES, formatChange } from "../../resources";
  import type { GoodMeta } from "../../session/protocol";
  import { boundsOf } from "../../state/market";
  import { amountText } from "../../state/stocks";
  import { lotsTyped } from "./marketText";

  type DealAmountProps = {
    good: GoodMeta;
    held: number;
    /** How many lots of it are in the deal: bought above zero, sold below. */
    lots: number;
    onLots: (lots: number) => void;
  };
  const { good, held, lots, onLots }: DealAmountProps = $props();

  /** How many lots a click is worth with Shift held. */
  const MANY = 10;

  /** The amount as it is being typed in, which is in the deal at once: written out again once it is done. */
  let typed = $state<string | null>(null);

  const name = $derived(RESOURCE_NAMES[good.resource]);
  const text = $derived(formatChange(lots * good.lot));
  const bounds = $derived(boundsOf(good, held));
  const lot = $derived(amountText(good.resource, good.lot));

  const move = (way: 1 | -1, { shiftKey }: MouseEvent | KeyboardEvent) => onLots(lots + way * (shiftKey ? MANY : 1));

  const onkeydown = (event: KeyboardEvent) => {
    if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      event.preventDefault();
      typed = null;
      move(event.key === "ArrowUp" ? 1 : -1, event);
    } else if (event.key === "Enter") {
      typed = null;
    }
  };
</script>

<!-- How much of a good is in the deal: bought with the plus, sold with the minus, by the lot. -->
<div class="flex items-center gap-1.5">
  <Tooltip
    content={lots > -bounds.sell ? `Sell ${lot}. Hold Shift for ${MANY} times as much.` : "You hold no more of it."}
  >
    <Button
      size="sm"
      icon="minus"
      aria-label="Sell more {name}"
      disabled={lots <= -bounds.sell}
      onclick={(event) => move(-1, event)}
    />
  </Tooltip>
  <input
    type="text"
    inputmode="numeric"
    autocomplete="off"
    aria-label="{name} in this deal: bought above zero, sold below"
    class={[
      "field-sizing-content h-7 min-w-17 shrink-0 grow rounded-sm border border-transparent bg-transparent text-center font-display text-lg font-semibold tabular-nums outline-none",
      "hover:border-line-strong focus:border-accent focus:bg-surface-sunken",
      lots === 0 && "text-fg-subtle",
    ]}
    value={typed ?? text}
    onfocus={(event) => event.currentTarget.select()}
    oninput={(event) => {
      typed = event.currentTarget.value;
      onLots(lotsTyped(typed, good.lot));
    }}
    onblur={() => (typed = null)}
    {onkeydown}
  />
  <Tooltip
    content={lots < bounds.buy
      ? `Buy ${lot}. Hold Shift for ${MANY} times as much.`
      : "There is no room for more of it."}
  >
    <Button
      size="sm"
      icon="plus"
      aria-label="Buy more {name}"
      disabled={lots >= bounds.buy}
      onclick={(event) => move(1, event)}
    />
  </Tooltip>
</div>
