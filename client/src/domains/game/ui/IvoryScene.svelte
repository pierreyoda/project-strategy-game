<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "../../../shared/ui/Icon.svelte";
  import SettlementDock from "./settlement/SettlementDock.svelte";
  import { formatQuantity } from "../resources";
  import type { SettlementPage } from "../session/protocol";
  import { LANDFALL as city, RING } from "./settlement/settlementSamples";
  import { YOU } from "./tile/tileSamples";
  import { tileLabel } from "./settlement/settlementText";
  import InspectorBar from "./inspector/InspectorBar.svelte";
  import GameToolbar from "./toolbar/GameToolbar.svelte";
  import { midGame, midGamePeople, midGameGrid } from "./toolbar/toolbarSamples";

  const { terrain }: { terrain: Snippet } = $props();
  let page = $state<SettlementPage>("districts");
  let open = $state(true);
  let selected = $state.raw<(typeof RING)[number] | null>(RING[1]);
  let zoom = $state(1);
  let notice = $state("");
  const tint = YOU.color;

  function pick(index: number) {
    selected = RING.find((t) => t.details.index === index) ?? null;
    page = "districts";
    notice = "";
  }
  function preview(action: string) {
    notice = action + " · Preview only";
  }
</script>

<div class="field" class:open>
  <div class="world" style:transform={"scale(" + zoom + ")"}>
    {@render terrain()}
    {#each RING as tile (tile.details.index)}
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
    <button
      class="citytag"
      onclick={() => {
        open = true;
        page = "districts";
      }}
    >
      <Icon name="territory" size="sm" />
      {city.name} <span>{formatQuantity(city.people.count)}</span>
    </button>
  </div>

  <div class="relative">
    <GameToolbar
      turn={37}
      resources={midGame}
      people={midGamePeople}
      grid={midGameGrid}
      market={{ open: false, onToggle: () => preview("Market") }}
      onGrid={() => preview("Electricity grid")}
    />
  </div>

  {#if open}
    <aside>
      <SettlementDock
        settlement={city}
        inHand={selected ?? RING[0]}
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
        onSwitch={() => preview("Switch power")}
        onDemolish={() => preview("Demolish")}
        onDistrict={() => preview("Expand district")}
        onRaise={() => preview("Raise settlement")}
        onDivision={() => preview("Recruit division")}
      />
    </aside>
  {/if}
  <div class="tools chamfer">
    <button disabled={zoom >= 1.4} aria-label="Zoom in" onclick={() => (zoom = Math.min(1.4, zoom + 0.2))}>
      <Icon name="plus" size="lg" />
    </button>
    <button
      aria-label="Center Landfall"
      onclick={() => {
        zoom = 1;
        open = true;
        pick(0);
      }}
    >
      <Icon name="locate" size="lg" />
    </button>
    <button disabled={zoom <= 0.8} aria-label="Zoom out" onclick={() => (zoom = Math.max(0.8, zoom - 0.2))}>
      <Icon name="minus" size="lg" />
    </button>
  </div>

  <div class="bottom">
    {#if notice}<button class="notice" onclick={() => (notice = "")}>{notice}<Icon name="close" /></button>{/if}
    {#if selected}
      <div class="inspector">
        <InspectorBar
          details={selected.details}
          slot={selected.slot}
          figures={selected.figures}
          {tint}
          viewer={YOU.nation}
          onClose={() => (selected = null)}
          onBuild={() => preview("Build")}
          onUpgrade={() => preview("Upgrade")}
          onSwitch={() => preview("Switch power")}
          onDemolish={() => preview("Demolish")}
          onDistrict={() => preview("Expand district")}
        />
      </div>
    {/if}
  </div>
</div>

<style>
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
  button:disabled {
    opacity: 0.5;
    cursor: default;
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
  .citytag,
  .tools,
  .notice {
    background: var(--color-navy);
    color: var(--color-ivory);
    box-shadow: var(--shadow-overlay);
  }
  .citytag,
  .notice,
  .tools button {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .citytag {
    position: absolute;
    top: 43px;
    transform: translateX(-50%);
    padding: 3px 9px;
    border-bottom: 2px solid var(--color-amber);
    text-transform: uppercase;
    font-weight: 700;
  }
  .citytag span {
    color: var(--color-signal);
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
    border-radius: 10px 0;
    overflow: hidden;
  }
  .tools button {
    padding: 11px;
    border-bottom: 1px solid var(--color-line);
  }
  .tools button:hover,
  .citytag:hover {
    background: var(--color-surface-overlay);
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
    button {
      transition: none;
    }
  }
</style>
