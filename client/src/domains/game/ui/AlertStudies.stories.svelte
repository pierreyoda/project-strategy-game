<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities, deposits } from "./landfallMap";
  import IvoryScene from "./IvoryScene.svelte";
  import AlertRow from "./alerts/AlertRow.svelte";
  import { ATTACKED, FULL, FULL_EVERYWHERE, LOW, MANY, NONE_LEFT } from "./alerts/alertSamples";
  import type { AlertPlaceView, OpenPlaces } from "../state/alerts";
  import type { SettlementPage } from "../session/protocol";
  import { LANDFALL, RING } from "./settlement/settlementSamples";
  import { YOU } from "./tile/tileSamples";
  import GridPanel from "./grid/GridPanel.svelte";
  import UnitPortrait from "./UnitPortrait.svelte";
  const { Story } = defineMeta({ title: "Game/Alerts/On the map", parameters: { layout: "fullscreen" } });
  const scenarios = ["Field", "Nine", "Narrow", "Many places"];
</script>

<script lang="ts">
  let railHeight = $state(0);
  let mode = $state(0),
    hidden = $state<string[]>([]),
    urgent = $state(false),
    dock = $state(true),
    page = $state<SettlementPage>("districts"),
    gridOpen = $state(false),
    off = $state(false);
  let target = $state<AlertPlaceView | null>(null);
  const city = $derived(
    target?.type === "settlement" ? { ...LANDFALL, name: target.name, id: target.settlement } : LANDFALL,
  );
  const open = $derived<OpenPlaces>({
    panels: gridOpen ? ["electricity"] : [],
    settlement: dock ? city.id : null,
    page,
    unit: target?.type === "unit" ? target.unit : null,
    tile: target?.type === "tile" ? target.tile : null,
  });
  const alerts = $derived(
    (mode === 1 || mode === 2
      ? MANY
      : [ATTACKED, urgent ? NONE_LEFT : LOW, mode === 3 ? FULL_EVERYWHERE : FULL, ...MANY.slice(-1)]
    ).filter((a) => !hidden.includes(a.id) && !(a.id === LOW.id && off)),
  );
  const shortage = $derived(urgent || mode === 1 || mode === 2);
  const grid = $derived({
    supply: 9,
    demand: (shortage ? 10 : 8) - (off ? 2 : 0),
    settlements: 2,
    short: shortage && !off ? [1] : [],
    dark: [],
    coming: 5,
  });
  function follow(place: AlertPlaceView) {
    target = place;
    gridOpen = place.type === "panel";
    if (place.type === "settlement") {
      dock = true;
      page = place.page;
    }
  }
  function reset(i: number) {
    mode = i;
    hidden = [];
    urgent = false;
    target = null;
    gridOpen = false;
    off = false;
    page = "districts";
    dock = true;
  }
</script>

<Story name="Landfall" asChild>
  <IvoryScene bind:open={dock} bind:page {city} {grid} onGrid={() => (gridOpen = !gridOpen)}>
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
  <div class="workspace" class:dock class:gridOpen>
    <div class="rail" bind:clientHeight={railHeight} class:narrow={mode === 2}>
      <AlertRow {alerts} {open} onFollow={follow} onPutAway={(id) => (hidden = [...hidden, id])} />
      {#if target?.type === "unit" && !gridOpen}
        <button class="report" onclick={() => (target = null)} aria-label="Close division report">
          <UnitPortrait type={target.unit === 4 ? "motorized_division" : "light_tank_division"} tint={YOU.color} />
          <span><b>{target.name}</b>{ATTACKED.rows[target.unit === 4 ? 0 : 1].note}</span> ×
        </button>
      {/if}
    </div>
  </div>
  <div class="picker" style:--rail={railHeight + "px"}>
    <nav aria-label="Alert scenarios">
      {#each scenarios as m, i (m)}<button aria-pressed={mode === i} onclick={() => reset(i)}>{m}</button>{/each}
      <button onclick={() => reset(mode)}>Reset</button>
    </nav>
    {#if mode === 0 || mode === 3}<nav>
        <button
          aria-pressed={urgent}
          onclick={() => {
            urgent = !urgent;
            off = false;
            hidden = hidden.filter((id) => id !== LOW.id);
          }}
        >
          Power shortage
        </button>
      </nav>{/if}
    {#if gridOpen}<div class="gridPanel">
        <GridPanel
          {grid}
          buildings={[
            {
              id: 1,
              tile: 1,
              type: "mine",
              power: -2,
              housing: 0,
              coords: RING[1].details.coords,
              level: 2,
              short: shortage && !off,
              on: !off,
              cutOff: false,
            },
          ]}
          onSwitch={(_, on) => (off = !on)}
          onShow={() => {
            gridOpen = false;
            dock = true;
            page = "districts";
          }}
          onClose={() => (gridOpen = false)}
        />
      </div>{/if}
  </div>
</Story>

<style>
  .workspace {
    position: fixed;
    top: calc(var(--spacing-toolbar) + 10px);
    left: 12px;
    right: 80px;
    pointer-events: none;
  }
  .dock {
    left: 378px;
  }
  .rail {
    margin: auto;
    max-width: 620px;
  }
  .narrow {
    max-width: 335px;
  }
  .picker {
    position: fixed;
    right: 76px;
    top: calc(var(--spacing-toolbar) + max(115px, var(--rail) + 24px));
    max-height: calc(100dvh - var(--spacing-toolbar) - max(125px, var(--rail) + 34px));
    overflow: auto;
    display: grid;
    justify-items: end;
    gap: 4px;
    max-width: calc(100vw - 90px);
  }
  nav {
    display: flex;
    flex-wrap: wrap;
    justify-content: end;
    background: #112e41;
    padding: 3px;
    border-radius: 9px 0;
    corner-shape: bevel;
    box-shadow: 0 2px 8px #112e4155;
    overflow: hidden;
  }
  nav button {
    cursor: pointer;
    font: 700 13px var(--font-display);
    padding: 4px 8px;
    color: #fff4d8;
  }
  nav button:hover {
    background: #34576b;
  }
  nav button[aria-pressed="true"] {
    background: #ffcb78;
    color: #112e41;
  }
  .gridPanel {
    width: min(360px, 100%);
    max-height: calc(100dvh - 314px);
    display: flex;
    overflow: auto;
  }
  .report {
    display: flex;
    align-items: center;
    margin: 10px auto;
    pointer-events: auto;
    background: #153449;
    color: #fff2d6;
    padding: 6px 12px;
    gap: 10px;
    border-bottom: 2px solid #ffc778;
    cursor: pointer;
    text-align: left;
    font-size: 12px;
  }
  .report b {
    display: block;
    color: #ffcb78;
    text-transform: uppercase;
    font: 700 16px var(--font-display);
  }
  @media (min-width: 1250px) {
    .gridOpen {
      right: 454px;
    }
  }
  @media (max-width: 1050px) {
    .picker {
      top: auto;
      max-height: 50vh;
      bottom: 12px;
      right: 10px;
    }
    .dock {
      left: 12px;
    }
    .workspace {
      right: 58px;
    }
    .gridPanel {
      max-height: 48vh;
    }
  }
</style>
