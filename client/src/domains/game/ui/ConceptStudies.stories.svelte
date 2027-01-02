<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities, deposits } from "./landfallMap";
  import IvoryScene from "./IvoryScene.svelte";
  import { createConceptChain } from "./concepts/chain.svelte";
  import ConceptChain from "./concepts/ConceptChain.svelte";
  import PeopleBreakdown from "./concepts/PeopleBreakdown.svelte";
  import ResourceBreakdown from "./concepts/ResourceBreakdown.svelte";
  import { heldText } from "./grid/gridText";
  import { formatQuantity } from "../resources";
  import { midGame, midGamePeople, midGameGrid } from "./toolbar/toolbarSamples";
  const { Story } = defineMeta({ title: "Game/Concepts/On the map", parameters: { layout: "fullscreen" } });
  const examples = [
    ["credits", "Credits"],
    ["food", "Depletion"],
    ["oil", "Storage"],
    ["electricity", "Power"],
    ["population", "People"],
  ] as const;
</script>

<script lang="ts">
  import { untrack } from "svelte";
  const chain = createConceptChain();
  let source: HTMLElement;
  function show(i: number) {
    chain.closeAll();
    chain.hoverOwner(examples[i][0], source);
  }
  function first(node: HTMLElement) {
    source = node;
    untrack(() => show(0));
    return () => chain.closeAll();
  }
</script>

<Story name="Landfall" asChild>
  <IvoryScene inspection={{ chain }}>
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
  </IvoryScene>
  <div class="picker" {@attach first}>
    <nav aria-label="Breakdown examples">
      {#each examples as entry, i (entry[0])}
        <button aria-pressed={chain.levels[0]?.concept.id === entry[0]} onclick={() => show(i)}>{entry[1]}</button>
      {/each}
    </nav>
  </div>
  <ConceptChain
    {chain}
    meta={(concept) =>
      concept.id === "population"
        ? formatQuantity(midGamePeople.count)
        : concept.resource && heldText(concept.resource, midGame, midGameGrid)}
  >
    {#snippet extra(concept)}
      {#if concept.id === "population"}<PeopleBreakdown people={midGamePeople} />
      {:else if concept.resource}<ResourceBreakdown
          resource={concept.resource}
          stocks={midGame}
          grid={midGameGrid}
          divisions={{ credits: 6 }}
          outposts={{ credits: -3 }}
        />
      {/if}
    {/snippet}
  </ConceptChain>
</Story>

<style>
  .picker {
    position: fixed;
    top: calc(var(--spacing-toolbar) + 16px);
    right: 72px;
    width: min(342px, calc(100vw - 90px));
    display: grid;
    gap: 4px;
  }
  nav {
    display: flex;
    padding: 3px;
    gap: 2px;
    box-shadow: 0 2px 6px #0e293755;
    background: #112e41;
    border-radius: 9px 0;
    corner-shape: bevel;
    overflow: hidden;
  }
  nav button {
    flex: auto;
    cursor: pointer;
    color: #fff4d8;
    font: 700 13px var(--font-display);
    padding: 4px;
  }
  nav button:hover {
    background: #34576b;
  }
  nav button[aria-pressed="true"] {
    background: #ffcb78;
    color: #112e41;
  }
</style>
