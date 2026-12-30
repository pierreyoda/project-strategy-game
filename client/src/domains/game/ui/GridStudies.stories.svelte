<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities as base, deposits } from "./landfallMap";
  import IvoryScene from "./IvoryScene.svelte";
  import { YOU, building } from "./tile/tileSamples";

  import GridPanel from "./grid/GridPanel.svelte";
  import { RING, DISTRICT, viewOf } from "./settlement/settlementSamples";
  import { buildingDrawing } from "../../map/entities";
  import { BuildingState, type GridMeta } from "../session/protocol";
  import { type GridBuilding, balanceOf } from "../state/grid";
  import { buildingName } from "../state/tileDetails";
  const { Story } = defineMeta({ title: "Game/Electricity/Proposals", parameters: { layout: "fullscreen" } });
  const plant = (tile: number, type: string, power: number, housing = 0): GridBuilding => ({
    id: tile,
    tile,
    type,
    power,
    housing,
    coords: RING[tile].details.coords,
    level: tile === 1 ? 2 : 1,
    short: false,
    on: true,
    cutOff: false,
  });
  const units = [
    plant(6, "solar_plant", 3),
    plant(1, "mine", -2),
    plant(2, "water_pump", -1),
    plant(4, "habitat", -1, 2000),
  ];
  const mapTile = (i: number) => {
    const { x, y } = RING[i].at;
    return (6 + y / 0.75) * map.columns + Math.floor(x + 9);
  };
</script>

<script lang="ts">
  let open = $state(true),
    locked = $state(false),
    offline = $state<number[]>([]);
  const supply = $derived(4 + (offline.includes(6) ? 0 : 3));
  const buildings = $derived.by(() => {
    let left = supply - 2;
    return units.map((b) => {
      const on = !offline.includes(b.id);
      const short = on && b.power < 0 && left + b.power < 0;
      if (on && !short && b.power < 0) left += b.power;
      return { ...b, on, short };
    });
  });
  const grid = $derived<GridMeta>({
    supply,
    demand: 2 + buildings.reduce((n, b) => n + (b.on && b.power < 0 ? -b.power : 0), 0),
    settlements: 2,
    short: buildings.filter((b) => b.short).map((b) => b.id),
    dark: [],
    coming: -2,
  });
  const balance = $derived(balanceOf(grid));
  const ring = $derived(
    RING.map((t) => {
      const b = buildings.find((b) => b.tile === t.details.index);
      if (!b) return t;
      const slot = t.details.building ?? building(b.type!, buildingName(b.type), 1, { id: b.id });
      return {
        ...viewOf(
          {
            ...(!t.details.building ? DISTRICT : t.details),
            coords: t.details.coords,
            index: b.tile,
            building: { ...slot, state: !b.on ? BuildingState.SwitchedOff : b.short ? BuildingState.Unpowered : 0 },
          },
          { ...t.figures, power: b.power, switched: { from: balance, to: balance + (b.on ? -b.power : b.power) } },
        ),
        at: t.at,
      };
    }),
  );
  const entities = $derived([
    ...base.filter((e) => !units.some((b) => mapTile(b.tile) === e.tile)),
    ...buildings.map((b) => {
      const tile = mapTile(b.tile);
      return {
        tile,
        id: tile,
        tint: YOU.color,
        ...buildingDrawing(b.type + "_" + b.level, b.level)!,
        emits: b.on && !b.short,
        disabled: !b.on || b.short,
      };
    }),
  ]);
  function change(ids: readonly number[], on: boolean) {
    if (locked) return;
    offline = on ? offline.filter((i) => !ids.includes(i)) : [...new Set([...offline, ...ids])];
  }
  function toggle() {
    open = !open;
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") open = false;
  }}
/>
<Story name="Landfall" asChild>
  <IvoryScene {grid} {ring} onGrid={toggle} onPower={(i) => change([i], offline.includes(i))}>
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
      {#if open}
        <div class="stage">
          <GridPanel
            tint={YOU.color}
            {grid}
            {buildings}
            unavailable={locked ? "Wait for the turn to resolve" : null}
            onSwitch={change}
            onShow={pick}
            onClose={toggle}
          />
          <div class="tools">
            <button aria-pressed={locked} onclick={() => (locked = !locked)}>Resolving</button>
            <button
              onclick={() => {
                locked = false;
                offline = [6];
              }}
            >
              Shortage
            </button>
            <button
              onclick={() => {
                locked = false;
                offline = [];
              }}
            >
              Reset
            </button>
          </div>
        </div>{/if}
    {/snippet}
  </IvoryScene>
</Story>

<style>
  .stage {
    position: fixed;
    top: calc(var(--spacing-toolbar) + 16px);
    right: 16px;
    z-index: 5;
    width: min(396px, calc(100vw - 32px));
    max-height: calc(100dvh - var(--spacing-toolbar) - 30px);
    overflow: auto;
    scrollbar-width: thin;
    font-variant-numeric: tabular-nums;
  }
  .tools {
    display: flex;
    gap: 2px;
    margin-bottom: 8px;
  }
  .tools button {
    background: var(--color-navy);
    color: var(--color-ivory);
    flex: 1;
    font: 700 15px var(--font-display);
    padding: 7px;
    cursor: pointer;
  }
  .tools {
    margin: 8px 0 0 auto;
    width: 76%;
  }
  .tools button {
    font-size: 13px;
    padding: 4px;
  }
  .stage button:hover {
    background: #34576b;
  }
  .stage button[aria-pressed="true"] {
    background: var(--color-amber);
    color: var(--color-ink);
  }
</style>
