<script lang="ts">
  import Icon from "../../../shared/ui/Icon.svelte";
  import type { Snippet } from "svelte";
  import SettlementTag from "./settlement/SettlementTag.svelte";
  import MapControls from "./MapControls.svelte";
  import SettlementDock from "./settlement/SettlementDock.svelte";

  import type { SettlementPage } from "../session/protocol";
  import { LANDFALL, RING } from "./settlement/settlementSamples";
  import { YOU } from "./tile/tileSamples";
  import { tileLabel } from "./settlement/settlementText";
  import InspectorBar from "./inspector/InspectorBar.svelte";
  import GameToolbar from "./toolbar/GameToolbar.svelte";
  import { midGame, midGamePeople, midGameGrid } from "./toolbar/toolbarSamples";

  let {
    terrain,
    hud,
    turn = 37,
    open = $bindable(true),
    city = LANDFALL,
    page = $bindable<SettlementPage>("districts"),
    onRaise,
    onDivision,
    inspection,
    unitView = false,
    study,
    grid = midGameGrid,
    onGrid,
    ring = RING,
    onPower,
    stocks = midGame,
    market,
  }: {
    terrain: Snippet;
    hud?: Snippet;
    turn?: number;
    open?: boolean;
    city?: typeof LANDFALL;
    page?: SettlementPage;
    onRaise?: () => void;
    onDivision?: (template: string) => void;
    inspection?: Pick<import("svelte").ComponentProps<typeof InspectorBar>, "chain" | "unavailable" | "onPreview">;
    unitView?: boolean;
    study?: Snippet<[typeof pick]>;
    grid?: typeof midGameGrid;
    onGrid?: () => void;
    ring?: typeof RING;
    onPower?: (tile: number) => void;
    stocks?: typeof midGame;
    market?: { open: boolean; onToggle: () => void };
  } = $props();

  function showCity() {
    open = true;
    page = "districts";
  }
  let selection = $state<number | null>(1);
  const selected = $derived(ring.find((t) => t.details.index === selection) ?? null);
  let zoom = $state(1);
  let notice = $state("");
  const tint = YOU.color;

  function pick(index: number) {
    selection = index;
    page = "districts";
    notice = "";
  }
  function preview(action: string) {
    notice = action + " · Preview only";
  }
</script>

<div class="field" class:open={open && !unitView} class:studying={!!study}>
  <div class="world" style:transform={"scale(" + zoom + ")"}>
    {@render terrain()}
    {#if !unitView}
      {#each ring as tile (tile.details.index)}
        <button
          type="button"
          class="hex"
          class:chosen={selected === tile}
          aria-pressed={selected === tile}
          aria-label={"Map · " + tileLabel(tile)}
          onclick={() => pick(tile.details.index)}
          style:left={tile.at.x * 121.94 + "px"}
          style:top={tile.at.y * 140.8 + "px"}
        >
          <svg viewBox="0 0 122 141" aria-hidden="true"><polygon points="61,2 120,36 120,105 61,139 2,105 2,36" /></svg>
        </button>
      {/each}
    {/if}
    <div class="citytag" style:transform={"scale(" + 1 / zoom + ")"}>
      <SettlementTag name={city.name} count={city.people.count} onclick={showCity} />
    </div>
  </div>

  <div class="relative">
    <GameToolbar
      concepts={inspection?.chain}
      {turn}
      resources={stocks}
      people={midGamePeople}
      {grid}
      market={market ?? { open: false, onToggle: () => preview("Market") }}
      onGrid={onGrid ?? (() => preview("Electricity grid"))}
    />
  </div>

  {#if open && !unitView}
    <aside>
      <SettlementDock
        chain={inspection?.chain}
        unavailable={inspection?.unavailable}
        settlement={{ ...city, ring }}
        inHand={selected ?? ring[0]}
        bind:section={page}
        inspecting={selected !== null}
        picture={null}
        viewer={YOU.nation}
        {tint}
        onPick={pick}
        onClose={() => (open = false)}
        onLocate={() => (zoom = 1)}
        onBuild={() => preview("Build")}
        onUpgrade={() => preview("Upgrade")}
        onSwitch={() => (onPower && selected ? onPower(selected.details.index) : preview("Switch power"))}
        onDemolish={() => preview("Demolish")}
        onDistrict={() => preview("Expand district")}
        onRaise={onRaise ?? (() => preview("Raise settlement"))}
        onDivision={onDivision ?? (() => preview("Recruit division"))}
      />
    </aside>
  {/if}
  <div class="tools">
    <MapControls
      centerLabel="Center Landfall"
      atMax={zoom >= 1.4}
      atMin={zoom <= 0.8}
      onZoom={(d) => (zoom = Math.min(1.4, Math.max(0.8, zoom + d * 0.2)))}
      onCenter={() => {
        zoom = 1;
        open = true;
        pick(0);
      }}
    />
  </div>
  <div class="bottom">
    {#if notice}<button class="notice" onclick={() => (notice = "")}>{notice}<Icon name="close" /></button>{/if}
    {#if selected && !unitView}
      <div class="inspector">
        <InspectorBar
          {...inspection}
          onOpen={inspection && !open ? () => (open = true) : undefined}
          details={selected.details}
          slot={selected.slot}
          figures={selected.figures}
          {tint}
          viewer={YOU.nation}
          onClose={() => (selection = null)}
          onBuild={() => preview("Build")}
          onUpgrade={() => preview("Upgrade")}
          onSwitch={() => (onPower && selected ? onPower(selected.details.index) : preview("Switch power"))}
          onDemolish={() => preview("Demolish")}
          onDistrict={() => preview("Expand district")}
        />
      </div>
    {/if}
    {@render hud?.()}
  </div>
</div>

{#if study}{@render study(pick)}{/if}

<style>
  .studying.open .world {
    left: 50%;
  }
  .studying .tools {
    display: none;
  }
  @media (width<1080px) {
    .studying.open .world {
      left: 40%;
    }
    .studying aside {
      display: none;
    }
    .studying.open .bottom {
      left: 16px;
    }
  }
  @media (width<600px) {
    .studying .world {
      top: 700px;
    }
    .studying .bottom {
      margin-top: 580px;
    }
  }

  .field {
    --dock: 344px;
    position: relative;
    height: 100dvh;
    min-height: 570px;
    overflow: hidden;
    font-family: var(--font-display);
    font-weight: 600;
  }
  .world {
    position: absolute;
    left: 50%;
    top: 46%;
    transition:
      transform 0.25s,
      left 0.25s;
  }
  .open .world {
    left: calc(50% + var(--dock) / 2);
  }
  button {
    cursor: pointer;
    transition:
      background 0.16s,
      color 0.16s;
  }

  .hex {
    position: absolute;
    width: 122px;
    height: 141px;
    transform: translate(-50%, -50%);
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
  }
  .hex svg {
    fill: #fff4db08;
    stroke: #fff4db88;
    stroke-width: 1.5;
  }
  .hex:hover svg,
  .hex:focus-visible svg,
  .hex.chosen svg {
    fill: #ffbf6922;
    stroke: var(--color-amber);
    stroke-width: 4;
    filter: drop-shadow(0 1px 2px #172e3c);
  }
  .notice {
    display: flex;
    align-items: center;
    gap: 7px;
    background: var(--color-navy);
    color: var(--color-ivory);
    box-shadow: var(--shadow-overlay);
  }
  .citytag {
    position: absolute;
    top: 43px;
    width: 0;
    transform-origin: top left;
    transition: transform 0.25s;
  }
  aside {
    position: absolute;
    top: calc(var(--spacing-toolbar) + 16px);
    bottom: 16px;
    left: 16px;
    width: var(--dock);
    display: flex;
    flex-direction: column;
    border-radius: 16px 0;
    overflow: hidden;
    max-height: 820px;
  }
  .tools {
    position: absolute;
    right: 16px;
    top: calc(var(--spacing-toolbar) + 16px);
  }
  .bottom {
    position: absolute;
    right: 16px;
    left: 16px;
    bottom: 16px;
    display: grid;
    justify-items: center;
    gap: 10px;
    font-family: var(--font-sans);
    font-weight: 400;
    pointer-events: none;
  }
  .open .bottom {
    left: calc(var(--dock) + 30px);
  }
  .bottom > * {
    pointer-events: auto;
  }
  .notice {
    padding: 8px 14px;
  }
  .inspector {
    display: flex;
    max-width: 100%;
    min-width: 0;
    max-height: 39vh;
    overflow: auto;
  }
  @media (width<1080px) {
    .field {
      --dock: 308px;
    }
  }
  @media (600px <= width < 960px) {
    .field {
      zoom: 0.75;
      height: calc(100dvh / 0.75);
    }
    .open .world {
      top: 40%;
    }
  }
  @media (width < 600px) {
    .field {
      height: auto;
      min-height: 100dvh;
      display: flex;
      flex-direction: column;
      gap: 12px;
      padding-bottom: 12px;
    }
    .open .world,
    .world {
      left: 50%;
      top: 270px;
      zoom: 0.84;
    }
    .tools {
      right: 6px;
      top: 75px;
    }
    aside,
    .bottom,
    .open .bottom {
      position: relative;
      inset: auto;
      width: calc(100% - 20px);
      margin: 0 auto;
    }
    aside {
      height: 618px;
      order: 2;
    }
    .open .bottom,
    .bottom {
      margin-top: 296px;
      order: 1;
    }
    .inspector {
      max-height: 300px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .world,
    .citytag,
    button {
      transition: none;
    }
  }
</style>
