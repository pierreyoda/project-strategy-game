<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities, deposits } from "./landfallMap";
  import IvoryScene from "./IvoryScene.svelte";
  import { YOU } from "./tile/tileSamples";

  import { midGame } from "./toolbar/toolbarSamples";
  import { marketWith } from "../state/testWorld";
  import { dealWithin, withLots, summaryOf, isMarketKey } from "../state/market";
  import type { Deal } from "../session/protocol";
  import MarketDesk from "./market/MarketDesk.svelte";
  import ConceptChain from "./concepts/ConceptChain.svelte";
  import { createConceptChain } from "./concepts/chain.svelte";
  import { onMount } from "svelte";
  const { Story } = defineMeta({ title: "Game/Market/Proposals", parameters: { layout: "fullscreen" } });
  function sample() {
    const market = marketWith();
    market.goods.forEach((g, i) => {
      const rate = (t: number) =>
        Math.round(
          1000 + 90 * Math.sin(t * 0.38 + i * 2) + 40 * Math.cos(t * 1.17 + i) + 6 * (t - 12) * (i % 2 ? -1 : 1),
        );
      g.past = Array.from({ length: 29 }, (_, t) => rate(t));
      g.rate = rate(29);
      const { quantity, limit } = midGame[g.resource];
      if (limit !== null) g.room = limit - quantity;
    });
    return market;
  }
</script>

<script lang="ts">
  const chain = createConceptChain();
  let open = $state(true);
  let stocks = $state(structuredClone(midGame)),
    market = $state(sample());
  let deal = $state<Deal>({ metals: 3, oil: -2 });
  const summary = $derived(summaryOf(market, deal, stocks.credits.quantity));
  function trade() {
    if (summary.left < 0 || !summary.lines.length) return;
    const { left, lines } = summary;
    stocks.credits.quantity = left;
    for (const line of lines) {
      const g = market.goods.find((g) => g.resource === line.resource)!;
      g.rate = line.rate;
      g.room -= line.amount;
      stocks[line.resource].quantity += line.amount;
    }
    deal = {};
  }
  function toggle() {
    open = !open;
  }
  onMount(() => {
    function key(e: KeyboardEvent) {
      if (e.defaultPrevented || e.target instanceof HTMLInputElement) return;
      if (isMarketKey(e) || (open && e.key === "Escape")) toggle();
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
</script>

<Story name="Landfall" asChild>
  <IvoryScene {stocks} market={{ open, onToggle: toggle }}>
    {#snippet terrain()}
      <div class="absolute -top-[704px] -left-[1158px]">
        <MapStoryStage {map} zoom={2.2}>
          {#snippet children(pixi, layout)}
            <DepositRenderer {pixi} {map} {layout} {deposits} />
            <MapEntityRenderer {pixi} {map} {layout} {entities} />
            <MapParticleRenderer {pixi} {map} {layout} {entities} {deposits} />
          {/snippet}
        </MapStoryStage>
      </div>
    {/snippet}
    {#snippet study()}
      {#if open}
        <div class="fixed inset-x-0 top-toolbar bottom-0 z-20">
          <MarketDesk
            {market}
            {stocks}
            {deal}
            {chain}
            nation="Landfall"
            turn={37}
            tint={YOU.color}
            onLots={(resource, lots) => (deal = dealWithin(market, withLots(deal, resource, lots), stocks))}
            onDeal={trade}
            onClose={toggle}
          />
        </div>
      {/if}
      <ConceptChain {chain} />
    {/snippet}
  </IvoryScene>
</Story>
