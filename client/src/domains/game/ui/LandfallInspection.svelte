<script module lang="ts">
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities, deposits } from "./landfallMap";

  import IvoryScene from "./IvoryScene.svelte";
  import { RING, viewOf } from "./settlement/settlementSamples";
  import { BuildingState } from "../session/protocol";
  import ConceptChain from "./concepts/ConceptChain.svelte";
  import { createConceptChain } from "./concepts/chain.svelte";
  const tiles = ["Capital", "Mine", "District", "Water", "Land", "Workshop", "Solar"];
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import type { SettlementPage } from "../session/protocol";
  import type { LANDFALL } from "./settlement/settlementSamples";
  let {
    city,
    controls,
    onRaise,
    onDivision,
    page = $bindable<SettlementPage>("districts"),
    locked = $bindable(false),
  }: {
    city?: typeof LANDFALL;
    controls?: Snippet;
    onRaise?: () => void;
    onDivision?: (template: string) => void;
    page?: SettlementPage;
    locked?: boolean;
  } = $props();
  const chain = createConceptChain();
  let offline = $state<number[]>([]);
  function power(index: number) {
    offline = offline.includes(index) ? offline.filter((i) => i !== index) : [...offline, index];
  }
  const ring = $derived(
    RING.map((t) => {
      const { building, index } = t.details;
      if (city && t.details.settlement && t.figures.holding) {
        const { people, level, raise, stage } = city;
        return {
          ...viewOf(
            { ...t.details, settlement: { ...t.details.settlement, stage } },
            { ...t.figures, holding: { ...t.figures.holding, people, level, raise } },
          ),
          at: t.at,
        };
      }
      if (!building || !offline.includes(index)) return t;
      return {
        ...viewOf({ ...t.details, building: { ...building, state: BuildingState.SwitchedOff } }, t.figures),
        at: t.at,
      };
    }),
  );
</script>

<div class="study">
  <IvoryScene
    {ring}
    {city}
    {onRaise}
    {onDivision}
    bind:page
    onPower={power}
    inspection={{ chain, unavailable: locked ? "Wait for the turn to resolve" : null }}
  >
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
    {#snippet study(pick)}
      {#if controls}{@render controls()}{:else}<div class="picker">
          <nav aria-label="Inspect tile">
            {#each tiles as t, i (t)}<button onclick={() => pick(i)}>{t}</button>{/each}
            <button aria-pressed={locked} onclick={() => (locked = !locked)}>Resolving</button>
          </nav>
        </div>
      {/if}<ConceptChain {chain} />
    {/snippet}
  </IvoryScene>
</div>

<style>
  .picker {
    position: fixed;
    top: calc(var(--spacing-toolbar) + 14px);
    right: 16px;
    display: grid;
    justify-items: end;
    gap: 3px;
    max-width: calc(100vw - 32px);
  }
  nav {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    background: #102d40;
    padding: 3px;
    border-radius: 10px 0;
    corner-shape: bevel;
    box-shadow: 0 3px 12px #102d4044;
  }
  button {
    color: #fff3d6;
    font: 700 15px var(--font-display);
    padding: 5px 12px;
    cursor: pointer;
  }
  button:hover {
    background: #356174;
  }
  button[aria-pressed="true"] {
    color: #102d40;
    background: var(--color-amber);
  }
  .study :global(.studying .tools) {
    display: block;
    top: calc(var(--spacing-toolbar) + 65px);
  }
  .study :global(.studying aside) {
    display: flex;
    box-shadow: 0 6px 20px #102d4059;
    corner-shape: bevel;
  }
  @media (min-width: 600px) {
    .study :global(.studying.open .bottom) {
      left: calc(var(--dock) + 30px);
    }
    .study :global(.studying.open .world) {
      left: calc(50% + var(--dock) / 2);
    }
  }
  @media (max-width: 600px) {
    .picker {
      max-width: 96vw;
      right: 2vw;
    }
    nav button {
      padding-inline: 6px;
    }
  }
</style>
