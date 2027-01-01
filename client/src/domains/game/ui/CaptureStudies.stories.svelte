<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities as base, deposits } from "./landfallMap";
  import { unitDrawing, buildingDrawing, SETTLEMENT_SPRITES, SettlementStage } from "../../map/entities";
  import { nationColor } from "../nations";
  import IvoryScene from "./IvoryScene.svelte";

  import CaptureCard from "./conquest/CaptureCard.svelte";
  import type { PrizeView } from "../state/conquest";
  import PrizesRenderer from "../../map/components/PrizesRenderer.svelte";
  const { Story } = defineMeta({ title: "Game/Capture card/On the map", parameters: { layout: "fullscreen" } });
  const labels = ["Settlement", "All stay", "Razed", "Outpost", "Refused"];
  const tile = 6 * map.columns + 7;
  const town = { tile, name: "Northgate", kind: "settlement" } as const;
  const samples: PrizeView[] = [
    { ...town, aftermath: { leaving: 30, razed: false }, refusal: null },
    { ...town, aftermath: { leaving: 0, razed: false }, refusal: null },
    { ...town, aftermath: { leaving: 100, razed: true }, refusal: null },
    { tile, name: "Logistics node", kind: "outpost", aftermath: { leaving: 0, razed: false }, refusal: null },
    { ...town, aftermath: null, refusal: "it takes a division with 3 active companies" },
  ];
  const city = SETTLEMENT_SPRITES[SettlementStage.City];
  const post = buildingDrawing("logistics_node_3", 3)!;
</script>

<script lang="ts">
  let scenario = $state(0),
    pointed = $state(false),
    pinned = $state(true);
  const prize = $derived(samples[scenario]);
  const visible = $derived(pointed || pinned);
  const drawing = $derived(prize.kind === "settlement" ? { sprite: city, token: null } : post);
  const entities = $derived([
    ...base.filter((e) => e.tile !== tile && e.tile !== tile - 1),
    {
      tile: tile - 1,
      id: tile - 1,
      ...unitDrawing("motorized_division")!,
      tint: nationColor(0),
      strength: { companies: 5, suppressed: 0, lost: prize.refusal ? 3 : 0 },
    },
    { tile, id: tile, ...drawing, tint: nationColor(1) },
  ]);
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

              <PrizesRenderer
                {pixi}
                {map}
                {layout}
                prizes={prize.aftermath ? [tile] : []}
                pointed={visible ? tile : null}
                color={nationColor(0)}
              />
            {/snippet}
          </MapStoryStage>
        </div>
        <button
          class="target"
          aria-label={"Inspect " + prize.name}
          aria-pressed={pinned}
          onpointerenter={() => (pointed = true)}
          onpointerleave={() => (pointed = false)}
          onfocus={() => (pointed = true)}
          onblur={() => (pointed = false)}
          onclick={() => (pinned = !pinned)}
        >
          <svg viewBox="0 0 122 141" aria-hidden="true"><polygon points="61,2 120,36 120,105 61,139 2,105 2,36" /></svg>
        </button>
        {#if visible}
          <div class="forecast"><CaptureCard {prize} {entities} /></div>
        {/if}
      {/snippet}
      {#snippet study()}
        <div class="dock">
          <nav class="cases" aria-label="Preview conditions">
            {#each labels as label, i (label)}<button aria-pressed={scenario === i} onclick={() => (scenario = i)}>
                {label}
              </button>{/each}
            <button aria-pressed={pinned} onclick={() => (pinned = !pinned)}>
              {pinned ? "Pinned" : "Hover target"}
            </button>
          </nav>
        </div>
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
    fill: transparent;
    stroke: transparent;
    stroke-width: 4;
  }
  .target:hover {
    fill: #ffbf5b30;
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
