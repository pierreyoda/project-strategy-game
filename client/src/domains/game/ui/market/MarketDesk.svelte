<script lang="ts">
  import { onMount } from "svelte";

  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { buildingDrawing } from "../../../map/entities";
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
    nation?: string;
    turn?: number;
    tint?: number;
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
  const {
    nation,
    turn,
    tint = 0x488ba9,
    market,
    stocks,
    deal,
    chain,
    unavailable = null,
    onLots,
    onDeal,
    onClose,
  }: MarketDeskProps = $props();

  const id = $props.id();
  let desk: HTMLElement;
  let chosen = $state<StoredResource | null>(null);

  const summary = $derived(summaryOf(market, deal, stocks.credits.quantity));
  const picked = $derived(market.goods.find(({ resource }) => resource === chosen) ?? market.goods[0]);
  const after = $derived(summary.lines.find(({ resource }) => resource === picked.resource)?.rate ?? null);

  const sprite = $derived(
    picked.resource === "oil"
      ? "oil_plant_2"
      : picked.resource === "vehicles" || picked.resource === "small_arms"
        ? "workshop_2"
        : "mine_2",
  );

  // what opened it has the focus again once it closes
  onMount(() => {
    const opener = document.activeElement;
    desk.focus();
    return () => opener instanceof HTMLElement && opener.focus();
  });
</script>

<div class="dock">
  <div class="desk" bind:this={desk} role="dialog" aria-labelledby="{id}-title" tabindex="-1">
    <header>
      <div>
        <small>
          {#if nation}{nation} ·
          {/if}{turn === undefined ? "Trade desk" : "Turn " + turn}
        </small>
        <h2 id="{id}-title"><ConceptTerm id="market" {chain} /></h2>
      </div>
      <p>Buying raises prices. Selling lowers them.<br />Prices ease back each turn.</p>
      <div class="sky"></div>
      <div class="art">
        <EntityPortrait sprite={buildingDrawing(sprite, 2)!.sprite} {tint} width={126} height={145} />
      </div>
      <Button variant="close" icon="close" aria-label="Close" onclick={onClose} />
    </header>
    <div class="layout">
      <div class="goods ivory">
        <MarketGoods
          {market}
          {stocks}
          {deal}
          picked={picked.resource}
          onPick={(resource) => (chosen = resource)}
          {onLots}
        />
      </div>
      <div class="plot"><PriceChart good={picked} {after} /></div>
      <div class="ticket"><DealPanel {summary} {unavailable} {onDeal} /></div>
    </div>
  </div>
</div>

<style>
  .dock {
    height: 100%;
    padding: 16px 12px;
    container: market / inline-size;
  }
  .desk {
    width: min(700px, 100%);
    margin-left: auto;
    max-height: 100%;
    overflow: auto;
    outline: none;
    border-radius: 14px 0;
    corner-shape: bevel;
    box-shadow: 0 12px 32px #071a2b77;
    border: 1px solid #163548;
    background: var(--color-navy);
  }
  header {
    min-height: 74px;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 16px 8px 22px;
    position: relative;
    overflow: hidden;
    background: linear-gradient(112deg, #102d40 32%, #458295 80%, #8bc2bc);
    border-bottom: 3px solid var(--color-amber);
    color: var(--color-ivory);
  }
  header :global(button) {
    position: relative;
  }
  header :global(h2 button) {
    color: inherit;
    text-transform: uppercase;
  }
  header :global(button[aria-label]) {
    margin-left: auto;
  }
  small,
  h2 {
    font: 700 13px/1.1 var(--font-display);
    letter-spacing: 0.07em;
    color: var(--color-signal);
    text-transform: uppercase;
  }
  h2 {
    font-size: 30px;
    color: inherit;
  }
  header p {
    font-size: 12px;
    line-height: 1.35;
    position: relative;
    z-index: 1;
  }
  .sky,
  .art {
    position: absolute;
    pointer-events: none;
  }
  .sky {
    inset: 0 0 0 55%;
    background: radial-gradient(circle at 65% 85%, #ffdfa3 0 41px, transparent 42px);
  }
  .sky:after {
    content: "";
    position: absolute;
    inset: 0;
    background: #18374a99;
    clip-path: polygon(0 100%, 24% 58%, 33% 76%, 54% 32%, 74% 77%, 90% 44%, 100% 80%, 100% 100%);
  }
  .art {
    right: 50px;
    bottom: -32px;
  }

  .layout {
    display: grid;
    grid-template-areas: "goods" "plot" "ticket";
    grid-template-columns: minmax(0, 1fr);
  }
  .goods {
    grid-area: goods;
    container: desk / inline-size;
    overflow: auto;
  }
  .plot {
    grid-area: plot;
    background: #102d40;
    display: grid;
    align-content: center;
    min-width: 0;
  }
  .ticket {
    grid-area: ticket;
    padding: 12px 16px;
    background: linear-gradient(115deg, #18364a, #102637);
    color: var(--color-ivory);
    border-top: 2px solid var(--color-signal);
  }

  @container market (min-width: 590px) {
    .layout {
      grid-template-columns: minmax(0, 1fr) 274px;
      grid-template-areas: "goods goods" "plot ticket";
    }
    .ticket {
      border-top: none;
      border-left: 1px solid #477082;
    }
    .plot :global(text[text-anchor="middle"]:has(+ text[text-anchor="end"])) {
      transform: translateX(-22px);
    }
  }
  @container market (width < 590px) {
    @media (height >= 44rem) {
      .ticket {
        position: sticky;
        bottom: 0;
        z-index: 2;
      }
    }
  }
  @container market (max-width: 590px) {
    header p {
      display: none;
    }
  }
  header > div:first-child {
    min-width: 0;
    max-width: 32%;
    z-index: 1;
  }
  small {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
