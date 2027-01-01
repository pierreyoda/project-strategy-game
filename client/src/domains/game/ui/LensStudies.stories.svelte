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
  const { Story } = defineMeta({ title: "Game/Lens panel/On the map", parameters: { layout: "fullscreen" } });
  import DepositLensRenderer from "../../map/components/DepositLensRenderer.svelte";
  import WorldOverlayRenderer from "./WorldOverlayRenderer.svelte";
  import { worldOf } from "../state/testWorld";
  import { NO_NATION } from "../session/protocol";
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
  let road = $state(false),
    start = $state(false),
    length = $state(0),
    built = $state(0);
  let lens = $state<Lens>({ kind: "resources", filter: "all" });
  const muted = $derived(lens.kind !== "none");
  const resources = $derived(lens.kind === "resources");
  function switchLens(kind: LensKind) {
    if (road) toggle();
    lens = lensToggled(lens, kind);
  }

  const path = $derived(length ? route.slice(0, length + 1) : []);
  const draft = $derived<RoadDraft>({
    title: !start ? "Nothing planned" : length ? "East road extension" : "From the east road",
    hint: start ? "Select a highlighted destination." : "Pick the highlighted end of the road east of Landfall.",
    refused: false,
    road: length
      ? {
          tiles: length,
          turns: length,
          cost: { credits: length * 20, metals: length * 10 },
          walk: { before: length, after: length / 2 },
          lacking: [],
        }
      : null,
  });
  function toggle() {
    road = !road;
    start = false;
    length = 0;
    if (road) {
      lens = NO_LENS;
      built = 0;
    }
  }
  function drop() {
    if (start) {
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
    <IvoryScene unitView>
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
                      refused: null,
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
        {#if road}<div class="draft">
            <RoadBar
              {draft}
              onLay={() => {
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
  .rack,
  .draft {
    position: fixed;
    right: 16px;
    bottom: 16px;
    max-width: calc(100vw - 32px);
  }
  @media (max-width: 899px), (max-height: 639px) {
    .scene.road .rack {
      bottom: 128px;
    }
  }
</style>
