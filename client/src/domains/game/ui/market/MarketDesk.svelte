<script lang="ts">
  import { onMount } from "svelte";

  import Button from "../../../../shared/ui/Button.svelte";
  import type { ResourceStock, StoredResource } from "../../resources";
  import type { Deal, MarketMeta } from "../../session/protocol";
  import { summaryOf } from "../../state/market";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import DealPanel from "./DealPanel.svelte";
  import MarketGoods from "./MarketGoods.svelte";
  import PriceChart from "./PriceChart.svelte";

  type MarketDeskProps = {
    market: MarketMeta;
    stocks: Record<StoredResource, ResourceStock>;
    /** The deal being made up, within what can be bought and sold. */
    deal: Deal;
    chain?: ConceptChain;
    /** Why no deal can be made for now; `null` lets it be. */
    unavailable?: string | null;
    /** Have so many lots of a good in the deal: bought above zero, sold below. */
    onLots: (resource: StoredResource, lots: number) => void;
    onDeal: () => void;
    onClose: () => void;
  };
  const { market, stocks, deal, chain, unavailable = null, onLots, onDeal, onClose }: MarketDeskProps = $props();

  const id = $props.id();
  let desk: HTMLElement;
  let chosen = $state<StoredResource | null>(null);

  const summary = $derived(summaryOf(market, deal, stocks.credits.quantity));
  const picked = $derived(market.goods.find(({ resource }) => resource === chosen) ?? market.goods[0]);
  const after = $derived(summary.lines.find(({ resource }) => resource === picked.resource)?.rate ?? null);

  // what opened it has the focus again once it closes
  onMount(() => {
    const opener = document.activeElement;
    desk.focus();
    return () => opener instanceof HTMLElement && opener.focus();
  });
</script>

<!--
  The market, over the map: what it trades on the left, and the deal being made up on the right. No modal dialog:
  the toolbar over it stays at hand, and so do the concept cards, which one would leave behind it.
-->
<div class="veil">
  <div class="desk" bind:this={desk} role="dialog" aria-labelledby="{id}-title" tabindex="-1">
    <header>
      <h2
        id="{id}-title"
        class="m-0 font-display text-[22px]/7 font-bold tracking-wider uppercase [&>button]:uppercase"
      >
        <ConceptTerm id="market" {chain} />
      </h2>
      <p class="m-0 min-w-0 text-xs text-ivory">
        Buying raises a price and selling lowers it. Each eases back a little every turn.
      </p>
      <Button variant="close" icon="close" class="ml-auto" aria-label="Close" onclick={onClose} />
    </header>
    <div class="body">
      <div class="goods ivory">
        <MarketGoods
          {market}
          {stocks}
          {deal}
          picked={picked.resource}
          onPick={(resource) => (chosen = resource)}
          {onLots}
        />
        <div class="mt-2">
          <PriceChart good={picked} {after} />
        </div>
      </div>
      <div class="deal ivory">
        <DealPanel {summary} {unavailable} {onDeal} />
      </div>
    </div>
  </div>
</div>

<style lang="postcss">
  @reference "../../../../index.css";

  .veil {
    @apply flex size-full items-start justify-center bg-[#060a0f]/62 px-3 pt-[min(3rem,4vh)] pb-3;
  }
  .desk {
    @apply max-h-full w-full max-w-285 overflow-auto border border-line-strong bg-surface shadow-overlay outline-none;
    @apply rounded-tl-cut-lg rounded-br-cut-lg chamfer;
    container: desk / inline-size;
  }
  header {
    @apply flex min-h-12 items-center gap-3 border-b-[3px] border-amber py-1.5 pr-2 pl-5;
    background: linear-gradient(112deg, #102d40 32%, #458295 80%, #8bc2bc);
    color: var(--color-ivory);
  }
  .body {
    @apply flex;
  }
  .goods {
    @apply min-w-0 flex-1 border-r border-line;
  }
  .deal {
    @apply flex w-85 shrink-0 flex-col px-5 pt-4 pb-3 *:grow;
  }
  /* no room for both side by side: the deal goes under the goods, and stays in sight on a window tall enough */
  @container desk (width < 60rem) {
    .body {
      @apply flex-col;
    }
    .goods {
      @apply border-r-0;
    }
    .deal {
      @apply z-2 w-full border-t border-line-strong bg-surface [@media(height>=44rem)]:sticky [@media(height>=44rem)]:bottom-0;
    }
  }
</style>
