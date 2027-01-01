<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities, deposits } from "./landfallMap";

  import IvoryScene from "./IvoryScene.svelte";
  import MapTools from "./MapTools.svelte";
  import LensPanel from "./LensPanel.svelte";
  import RoadBar from "./road/RoadBar.svelte";
  import RoadPlanRenderer from "../../map/components/RoadPlanRenderer.svelte";
  import {
    type Lens,
    type LensKind,
    filteredDeposits,
    lensForKey,
    NO_LENS,
    lensFiltered,
    lensToggled,
  } from "../state/lens";
  import { isRoadKey, type RoadDraft } from "../state/roads";
  const { Story } = defineMeta({ title: "Game/Road bar on the map", parameters: { layout: "fullscreen" } });
  import DepositLensRenderer from "../../map/components/DepositLensRenderer.svelte";
  import WorldOverlayRenderer from "./WorldOverlayRenderer.svelte";
  import { worldOf } from "../state/testWorld";
  import { NO_NATION } from "../session/protocol";
  import { midGame } from "./toolbar/toolbarSamples";
  import { lackingOf } from "../state/stocks";
  import ConceptChain from "./concepts/ConceptChain.svelte";
  import { createConceptChain } from "./concepts/chain.svelte";
  const scenarios = ["Start", "Planned", "Shortage", "Blocked", "Resolving"];
  const nations = [
    { id: 0, name: "Free Cities of Aurel" },
    { id: 1, name: "The Southern Compact" },
    { id: 2, name: "Kessrin Directorate" },
  ];
  const world = worldOf(
    map.columns,
    {},
    Array.from(map.terrain, (terrain, i) => {
      const x = (i % map.columns) - 9,
        y = Math.floor(i / map.columns) - 6;
      const owner = terrain < 2 ? NO_NATION : x >= 3 + y * 0.45 ? 1 : x <= -4 + y * 0.35 ? 2 : 0;
      return { owner, supplied: owner === 0 && Math.abs(x) + Math.abs(y) < 4 };
    }),
  );
  world.tileSphere.set(world.tileOwner);
  const origin = 6 * map.columns + 10;
  const route = [origin, origin + 1, origin + 2];
</script>

<script lang="ts">
  const chain = createConceptChain();
  let scenario = $state(1),
    stocks = $state(structuredClone(midGame));
  function preview(i: number) {
    scenario = i;
    road = true;
    start = i !== 0;
    length = i === 0 || i === 3 ? 0 : 2;
    built = 0;
    lens = NO_LENS;
    stocks = structuredClone(midGame);
    if (i === 2) stocks.metals.quantity = 5;
  }
  let road = $state(true),
    start = $state(true),
    length = $state(2),
    built = $state(0);
  let lens = $state<Lens>(NO_LENS);
  const muted = $derived(lens.kind !== "none");
  const resources = $derived(lens.kind === "resources");
  function switchLens(kind: LensKind) {
    if (road) toggle();
    lens = lensToggled(lens, kind);
  }

  const path = $derived(length ? route.slice(0, length + 1) : []);
  const draft = $derived<RoadDraft>({
    title: !start ? "Nothing planned" : length ? "East road extension" : "From the east road",
    hint:
      scenario === 3
        ? "No road over a rival’s land."
        : start
          ? "Select a highlighted destination."
          : "Pick the highlighted end of the road east of Landfall.",
    refused: scenario === 3,
    road: length
      ? {
          tiles: length,
          turns: length,
          cost: { credits: length * 20, metals: length * 10 },
          walk: { before: length, after: length / 2 },
          lacking: lackingOf({ credits: length * 20, metals: length * 10 }, stocks),
        }
      : null,
  });
  function toggle() {
    road = !road;
    scenario = -1;
    start = false;
    length = 0;
    if (road) {
      lens = NO_LENS;
      built = 0;
    }
  }
  function drop() {
    if (start) {
      scenario = 0;
      start = false;
      length = 0;
    } else toggle();
  }
  function key(e: KeyboardEvent) {
    if (e.repeat) return;
    const kind = lensForKey(e);
    if (kind) {
      e.preventDefault();
      switchLens(kind);
      return;
    }
    if (isRoadKey(e)) {
      e.preventDefault();
      toggle();
    } else if (road && e.key === "Escape") drop();
  }
</script>

<svelte:window onkeydown={key} />
<Story name="Landfall" asChild>
  <div class="scene" class:road>
    <IvoryScene unitView {stocks}>
      {#snippet terrain()}
        <div class="absolute -top-[704px] -left-[1158px]">
          <MapStoryStage {muted} {map} zoom={2.2}>
            {#snippet children(pixi, layout)}
              <RoadPlanRenderer
                {pixi}
                {map}
                {layout}
                works={built ? [route.slice(0, built + 1)] : []}
                sketch={road
                  ? {
                      start: start ? origin : null,
                      path,
                      tag: length ? { tiles: length, turns: length } : null,
                      barred: [],
                      refused: scenario === 3 ? { tile: origin + 2, text: "Rival land" } : null,
                    }
                  : null}
                {muted}
              />
              <DepositRenderer {muted} hidden={resources} {pixi} {map} {layout} {deposits} />
              <MapEntityRenderer dimmed={resources} {pixi} {map} {layout} {entities} />
              <MapParticleRenderer {muted} hidden={resources} {pixi} {map} {layout} {entities} {deposits} />
              <WorldOverlayRenderer
                {pixi}
                {world}
                {layout}
                viewer={0}
                shown={lens.kind === "political" ? "territory" : lens.kind === "supply" ? "supply" : null}
                supplyMarks={lens.kind === "supply"
                  ? [
                      { tile: origin - 1, kind: "source" },
                      { tile: origin - 1 - 2 * map.columns + 2, kind: "unit" },
                    ]
                  : []}
              />
              {#if lens.kind === "resources"}<DepositLensRenderer
                  {pixi}
                  {map}
                  {layout}
                  deposits={filteredDeposits(deposits, lens.filter)}
                />{/if}
            {/snippet}
          </MapStoryStage>
        </div>
        {#if road}
          {#each route as tile, i (tile)}
            {#if start ? i > 0 : i === 0}
              <button
                class="spot"
                style:left={(i + 1) * 121.94 + "px"}
                aria-label={i ? "Extend by " + i + (i === 1 ? " tile" : " tiles") : "Start at east road"}
                onclick={() => {
                  start = true;
                  length = i;
                  scenario = stocks.metals.quantity < i * 10 ? 2 : i ? 1 : -1;
                }}
              >
                <svg viewBox="0 0 122 141" aria-hidden="true">
                  <polygon points="61,3 119,36 119,105 61,138 3,105 3,36" />
                </svg>
              </button>
            {/if}
          {/each}
        {/if}
      {/snippet}
      {#snippet study()}
        <div class="rack">
          <MapTools {road} onRoad={toggle} rail>
            <LensPanel
              {lens}
              {nations}
              viewer={0}
              onToggle={switchLens}
              onFilter={(filter) => (lens = lensFiltered(lens, filter))}
            />
          </MapTools>
        </div>
        <div class="choices">
          <nav aria-label="Planning scenarios">
            {#each scenarios as d, i (d)}<button aria-pressed={scenario === i} onclick={() => preview(i)}>
                {d}
              </button>{/each}
          </nav>
        </div>
        <ConceptChain {chain} />
        {#if road}<div class="draft">
            <RoadBar
              {draft}
              {chain}
              unavailable={scenario === 4 ? "Wait for the turn to resolve" : null}
              onLay={() => {
                stocks.credits.quantity -= 20 * length;
                stocks.metals.quantity -= 10 * length;
                built = length;
                toggle();
              }}
              onDrop={drop}
            />
          </div>{/if}
      {/snippet}
    </IvoryScene>
  </div>
</Story>

<style>
  .scene :global(.studying .tools) {
    display: block;
  }
  .scene.road :global(.citytag) {
    display: none;
  }
  .scene.road :global(.world) {
    translate: -12vw 0;
  }
  .spot {
    position: absolute;
    width: 122px;
    transform: translate(-50%, -50%);
    cursor: pointer;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
    fill: #ffd37b30;
    stroke: #ffcf77;
    stroke-width: 4;
  }
  .spot:hover {
    fill: #fff0aa70;
    stroke: white;
  }
  .rack {
    position: fixed;
    bottom: 15px;
    right: 16px;
  }
  .choices {
    position: fixed;
    top: calc(var(--spacing-toolbar) + 16px);
    left: 16px;
    display: grid;
    gap: 3px;
    box-shadow: 0 4px 14px #102d4055;
  }
  nav {
    display: flex;
    gap: 2px;
    background: #102d40;
    padding: 3px;
    border-radius: 10px 0;
    corner-shape: bevel;
    overflow: hidden;
  }
  nav button {
    flex: auto;
    padding: 6px 12px;
    font: 700 15px var(--font-display);
    color: var(--color-ivory);
    cursor: pointer;
  }
  nav button:hover {
    background: #356174;
  }
  nav button[aria-pressed="true"] {
    background: var(--color-amber);
    color: #102d40;
  }
  .draft {
    position: fixed;
    bottom: 20px;
    left: 50%;
    transform: translateX(-50%);
    width: min(828px, 100vw - 32px);
  }
  @media (max-width: 899px), (max-height: 639px) {
    .rack {
      bottom: 165px;
    }
  }
  @media (max-width: 680px) {
    .choices {
      max-width: calc(100vw - 84px);
    }
    nav {
      flex-wrap: wrap;
    }
  }
</style>
