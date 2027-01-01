<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities as base, deposits } from "./landfallMap";
  import { unitDrawing } from "../../map/entities";
  import { nationColor } from "../nations";
  import IvoryScene from "./IvoryScene.svelte";
  import ConceptChain from "./concepts/ConceptChain.svelte";
  import { createConceptChain } from "./concepts/chain.svelte";
  import AttackCard from "./attack/AttackCard.svelte";
  import AttackSheet from "./attack/AttackSheet.svelte";
  import { IN_FOREST, ON_FORT, CORNERED, DONE } from "./attack/attackSamples";
  const { Story } = defineMeta({ title: "Game/Attack card/On the map", parameters: { layout: "fullscreen" } });
  const cases = [IN_FOREST, ON_FORT, CORNERED, DONE];
  const labels = ["Forest", "Fort", "Cornered", "Already attacked"];
  const origin = 6 * map.columns + 6;
</script>

<script lang="ts">
  const chain = createConceptChain();
  let pointed = $state(false),
    pinned = $state(true);
  let scenario = $state(0),
    locked = $state(false),
    open = $state(false),
    ordered = $state(false);
  const attack = $derived(ordered ? DONE : cases[scenario]);
  const entities = $derived([
    ...base.filter((e) => e.tile !== origin && e.tile !== origin + 1),
    ...[attack.attacker, attack.target].map((u, i) => ({
      tile: origin + i,
      id: origin + i,
      ...unitDrawing(u.type)!,
      tint: nationColor(u.owner),
      strength: u.strength,
      spent: u.hasAttacked,
    })),
  ]);
  function reset(i: number) {
    scenario = i;
    ordered = false;
    open = false;
    locked = false;
  }
</script>

<Story name="Landfall" asChild>
  <div class="scene">
    <IvoryScene unitView>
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
        <button
          class="target"
          aria-label="Inspect attack target"
          onpointerenter={() => (pointed = true)}
          onpointerleave={() => (pointed = false)}
          onfocus={() => (pointed = true)}
          onblur={() => (pointed = false)}
          onclick={() => (open = true)}
        >
          <svg viewBox="0 0 122 141" aria-hidden="true"><polygon points="61,2 120,36 120,105 61,139 2,105 2,36" /></svg>
        </button>
        {#if !open && (pointed || pinned)}
          <div class="forecast">
            <AttackCard {attack} />
          </div>
        {/if}
      {/snippet}
      {#snippet study()}
        <div class="dock">
          {#if open}
            <AttackSheet
              {attack}
              {chain}
              unavailable={locked ? "Wait for the turn to resolve" : null}
              onAttack={() => {
                ordered = true;
                open = false;
              }}
              onClose={() => (open = false)}
            />
          {:else}
            <nav>
              <button aria-pressed={pinned} onclick={() => (pinned = !pinned)}>
                {pinned ? "Pinned" : "Hover target"}
              </button><button onclick={() => (open = true)}>
                {ordered ? "Attack ordered · Inspect" : "Full forecast"}
              </button><button onclick={() => reset(scenario)}>Reset</button>
            </nav>
          {/if}
          <nav class="cases" aria-label="Preview conditions">
            {#each labels as label, i (label)}<button
                aria-pressed={i === scenario && !ordered}
                onclick={() => reset(i)}
              >
                {label}
              </button>{/each}<button aria-pressed={locked} onclick={() => (locked = !locked)}>Resolving</button>
          </nav>
        </div>
        <ConceptChain {chain} />
      {/snippet}
    </IvoryScene>
  </div>
</Story>

<style>
  .scene :global(.world) {
    translate: calc(305px - 17vw) 0;
  }
  .target {
    position: absolute;
    left: -244px;
    width: 122px;
    transform: translate(-50%, -50%);
    cursor: pointer;
    fill: #ff68441a;
    stroke: #ffb35e;
    stroke-width: 4;
  }
  .target:hover {
    fill: #ff684445;
  }
  .dock {
    position: fixed;
    right: 16px;
    bottom: 16px;
    width: min(510px, 100vw - 32px);
    max-height: calc(100dvh - var(--spacing-toolbar) - 32px);
    overflow: auto;
    scrollbar-width: thin;
    display: grid;
    gap: 8px;
  }
  nav {
    display: flex;
    gap: 2px;
  }
  nav button {
    flex: 1;
    background: #142d40;
    color: var(--color-ivory);
    font: 700 15px var(--font-display);
    padding: 7px 3px;
    cursor: pointer;
  }
  nav button:hover {
    background: #315c6b;
  }
  nav button[aria-pressed="true"] {
    background: var(--color-amber);
    color: #102d40;
  }
  .cases button {
    font-size: 13px;
    flex: auto;
    padding: 5px 3px;
  }
  .forecast {
    position: absolute;
    left: -169px;
    bottom: -26px;
    pointer-events: none;
  }
  @media (max-width: 640px) {
    .scene :global(.world) {
      translate: calc(244px - 22vw) 0;
    }
    .forecast {
      left: -244px;
      top: -80px;
      bottom: auto;
      transform: translate(-35%, -100%);
    }
  }
</style>
