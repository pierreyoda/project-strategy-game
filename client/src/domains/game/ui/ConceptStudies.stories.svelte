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
  const { Story } = defineMeta({ title: "Game/Concepts/Proposals", parameters: { layout: "fullscreen" } });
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
  let design = $state(0),
    example = $state(0);
  let source: HTMLElement;
  function show(i: number) {
    example = i;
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
    <nav aria-label="Concept design">
      {#each ["A · Civic", "B · Ledger", "C · Observatory", "Current"] as name, i (name)}
        <button
          aria-pressed={i === design}
          onclick={() => {
            design = i;
            show(example);
          }}
        >
          {name}
        </button>
      {/each}
    </nav>
    <nav aria-label="Breakdown examples">
      {#each examples as entry, i (entry[0])}
        <button aria-pressed={chain.levels[0]?.concept.id === entry[0]} onclick={() => show(i)}>{entry[1]}</button>
      {/each}
    </nav>
  </div>
  <div class:pass={design !== 3} class:ledger={design === 1} class:night={design === 2}>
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
  </div>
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
  .pass :global([role="tooltip"]) {
    --color-fg: #153347;
    --color-fg-muted: #314b59;
    --color-fg-subtle: #536674;
    --color-line: #d8ceb6;
    --color-accent: #086367;
    --color-success: #106553;
    --color-danger: #a33529;
    --color-warning: #974712;
    --color-line-strong: #bdaf8e;
    --color-surface-raised: #fff7df;
    background: linear-gradient(112deg, #fff9ea, #f3e7cc);
    border: 1px solid #123044;
    border-radius: 12px 0;
    padding: 0 15px 0 11px;
    color: var(--color-fg-muted);
    font: 500 13px/1.45 var(--font-sans);
    box-shadow: 0 5px 14px #06182855;
    max-width: calc(100vw - 16px);
  }
  .pass :global([role="tooltip"] > div:first-child) {
    margin: 0 -15px 9px -11px;
    padding: 8px 12px;
    min-height: 42px;
    gap: 6px;
    background: linear-gradient(110deg, #102b40, #285467);
    border-bottom: 2px solid #ffc779;
    --color-fg: #fff4dd;
    --color-accent: #8ce4d9;
  }
  .pass :global([role="tooltip"] > div:first-child > span:first-child) {
    font-size: 16px;
    line-height: 1.1;
    font-weight: 700;
  }
  .pass :global([role="tooltip"] > div:first-child svg) {
    color: #ffcb78;
    width: 19px;
    height: 19px;
    flex-shrink: 0;
  }
  .pass :global([role="tooltip"] > div:first-child > span:nth-child(2)) {
    font: 700 13px/1.2 var(--font-display);
    padding: 3px 7px;
    background: #ffce81;
    color: #102e41;
    border: 0;
    border-radius: 5px 0;
    corner-shape: bevel;
    text-align: center;
    flex-shrink: 0;
  }
  .pass :global([role="tooltip"] p) {
    margin: 0;
    font: inherit;
  }

  .pass :global(.row) {
    align-items: center;
    padding: 1px 6px;
    line-height: 21px;
  }
  .pass :global(.row:nth-child(even)) {
    background: #112e410a;
  }
  .pass :global(.num) {
    font-size: 16px;
    font-weight: 700;
  }
  .pass :global(.rule) {
    margin: 4px 0 0;
    background: none;
  }
  .pass :global(.row.total) {
    background: #17384b;
    color: #fff4d8;
    padding: 3px 7px;
    --color-fg: #fff3d4;
    --color-success: #90ead3;
    --color-danger: #ffad98;
    border-radius: 6px 0;
    corner-shape: bevel;
  }
  .pass :global(.row.warning) {
    background: #f8d7a1;
    color: #783715;
    margin-top: 3px;
    --color-warning: #783715;
  }
  .pass :global([role="tooltip"] > .border-dashed) {
    padding: 6px 54px 6px 11px;
    margin: 9px -15px 0 -11px;
    background: #e6d9bb;
    border: none;
    color: #354e5c;
    min-height: 30px;
  }
  .pass :global([role="tooltip"] > div:last-child) {
    right: 16px;
    bottom: 6px;
    font-size: 12px;
    font-weight: 700;
    color: #354e5c;
  }
  .pass :global([role="tooltip"] > .pointer-events-none) {
    top: 49px;
    bottom: 37px;
    right: 6px;
    width: 3px;
    background: #142e411f;
  }
  .pass :global([role="tooltip"] > .pointer-events-none > div) {
    background: linear-gradient(#eaa337, #15746e);
    box-shadow: none;
  }
  .pass :global([role="tooltip"]:not(:first-child) > div:first-child) {
    border-color: #86d8cc;
  }
  .ledger :global([role="tooltip"]) {
    width: 282px;
    font-size: 12.5px;
    background: #fff8e7;
  }
  .ledger :global([role="tooltip"] > div:first-child) {
    background: #f4dfb6;
    --color-fg: #15384b;
    --color-accent: #106553;
    border-color: #15384b;
    min-height: 34px;
    padding: 5px 10px;
    margin-bottom: 6px;
  }
  .ledger :global([role="tooltip"] > div:first-child svg) {
    color: #12354a;
    width: 16px;
    height: 16px;
  }
  .ledger :global([role="tooltip"] > div:first-child > span:nth-child(2)) {
    background: #15384b;
    color: #ffdc91;
  }
  .ledger :global(.row) {
    line-height: 18px;
    padding: 0 4px;
  }
  .ledger :global(.row.total) {
    background: #c9e6d9;
    color: #10384a;
    --color-fg: #12354a;
    --color-success: #106553;
    --color-danger: #a33529;
    padding: 2px 4px;
  }
  .ledger :global([role="tooltip"] > .border-dashed) {
    background: #163649;
    color: #fff3d8;
    margin-top: 6px;
    font-size: 11px;
  }
  .ledger :global([role="tooltip"] > div:last-child) {
    color: #ffcc78;
  }
  .ledger :global([role="tooltip"] > .pointer-events-none) {
    top: 40px;
  }
  .night :global([role="tooltip"]) {
    background: linear-gradient(125deg, #183c52, #0e283c);
    border-color: #417082;
    --color-fg: #fff4d8;
    --color-fg-muted: #e0e9e9;
    --color-fg-subtle: #acc8ce;
    --color-accent: #89e3d8;
    --color-success: #91e4c9;
    --color-danger: #ffb29c;
    --color-line: #385669;
    --color-surface-raised: #21475a;
  }
  .night :global([role="tooltip"] > div:first-child) {
    background: #0d2639;
    border-color: #73cfc6;
  }
  .night :global([role="tooltip"] > div:first-child > span:nth-child(2)) {
    color: #ffe0a2;
    background: #295068;
  }
  .night :global(.row:nth-child(even)) {
    background: #ffffff08;
  }
  .night :global(.row .num) {
    padding: 0 7px;
    background: #10293c;
    border-radius: 5px 0;
    corner-shape: bevel;
  }
  .night :global(.row.total) {
    background: #ffda93;
    color: #153447;
  }
  .night :global(.row.warning) {
    background: #573b34;
    color: #ffdcaa;
    --color-warning: #ffd696;
  }
  .night :global([role="tooltip"] > .border-dashed) {
    background: #0a2234;
    color: #d4e5e9;
  }
  .night :global([role="tooltip"] > div:last-child) {
    color: #ffcc78;
  }
  .night :global([role="tooltip"] > .pointer-events-none > div) {
    background: #ffcc78;
  }
</style>
