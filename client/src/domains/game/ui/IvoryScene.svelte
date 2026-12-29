<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "../../../shared/ui/Icon.svelte";
  import EntityPortrait from "../../map/components/EntityPortrait.svelte";
  import { SETTLEMENT_SPRITES } from "../../map/entities";
  import { formatChange, formatQuantity } from "../resources";
  import type { SettlementPage } from "../session/protocol";
  import { LANDFALL as city, RING, MAYOR } from "./settlement/settlementSamples";
  import { YOU } from "./tile/tileSamples";
  import { tileLabel } from "./settlement/settlementText";
  import LeaderPortrait from "./leaders/LeaderPortrait.svelte";
  import DistrictList from "./settlement/DistrictList.svelte";
  import SettlementBalance from "./settlement/SettlementBalance.svelte";
  import SettlementMayor from "./settlement/SettlementMayor.svelte";
  import SettlementPeople from "./settlement/SettlementPeople.svelte";
  import SettlementDivisions from "./settlement/SettlementDivisions.svelte";
  import Amounts from "./building/Amounts.svelte";
  import InspectorBar from "./inspector/InspectorBar.svelte";
  import GameToolbar from "./toolbar/GameToolbar.svelte";
  import { midGame, midGamePeople, midGameGrid } from "./toolbar/toolbarSamples";

  const { terrain }: { terrain: Snippet } = $props();
  const tabs = [
    ["districts", "district", "Districts"],
    ["people", "population", "People"],
    ["balance", "balance", "Balance"],
    ["divisions", "division", "Divisions"],
  ] as const;
  let page = $state<SettlementPage>("districts");
  let open = $state(true);
  let selected = $state.raw<(typeof RING)[number] | null>(RING[1]);
  let zoom = $state(1);
  let notice = $state("");
  const tint = YOU.color;
  const target = city.raise!.next.people;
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
    <aside class="chamfer">
      <div class="sky">
        <svg viewBox="0 0 360 150" preserveAspectRatio="none" aria-hidden="true">
          <circle cx="266" cy="59" r="44" fill="#ffe4a8" />
          <path
            fill="#fff3c9"
            opacity=".8"
            d="M92 54h135l-17-4h-19l-16-9h-29l-9 5h-21zM275 41h85V30h-24l-12-4h-19l-11 9z"
          />
          <path fill="#78a8ac" d="M0 94 93 47l57 42 46-21 36 17 58-38 70 35v68H0z" />
          <path fill="#4a828e" d="M0 111 68 67l38 23 22-4 38 13 68-17 21 5 41-15 64-15v93H0z" />
          <path fill="#285a68" d="M0 124 126 86l32 21 58-4 94-7 50-22v76H0z" />
        </svg>
        <div class="colony">
          <EntityPortrait sprite={SETTLEMENT_SPRITES[city.stage]} {tint} width={148} height={171} />
        </div>
        <div class="shade"></div>
        <div class="title">
          <small><Icon name="territory" size="sm" /> Capital · Colony</small>
          <h1>{city.name}</h1>
        </div>
        <button class="close" aria-label="Close settlement" onclick={() => (open = false)}>
          <Icon name="close" />
        </button>
      </div>
      <button class="mayor" aria-pressed={page === "mayor"} onclick={() => (page = "mayor")}>
        <div class="portrait"><LeaderPortrait seed={0} leader={MAYOR} {tint} /></div>
        <div><small>Mayor</small><b>{MAYOR.name}</b></div>
        <Icon name="chevron-right" />
      </button>
      <div class="ivory contents">
        <nav>
          {#each tabs as [id, icon, label] (id)}
            <button aria-pressed={id === page} onclick={() => (page = id)}>
              <Icon name={icon} size="lg" />{label}
            </button>
          {/each}
        </nav>
        <div class="scroller">
          {#if page === "districts"}
            <button class="growth" onclick={() => (page = "people")}>
              <span class="flex items-center gap-2">
                <Icon name="population" size="lg" /><strong>{formatQuantity(city.people.count)}</strong><span
                  class="text-success"
                >
                  {formatChange(city.people.change)}
                </span><small class="ml-auto">Town · {formatQuantity(target)}</small>
              </span>
              <span class="track"><i style:width={(100 * city.people.count) / target + "%"}></i></span>
            </button>
            <div class="heading">
              <h2>Districts</h2>
              <small>{city.districts.total} of {city.districts.most} · {city.districts.free} free</small>
            </div>
            <DistrictList ring={RING} selected={selected?.details.index ?? -1} {tint} onPick={pick} />
          {:else}
            <div class="flex flex-col gap-3 p-4">
              {#if page === "balance"}<SettlementBalance balance={city.balance} />
              {:else if page === "people"}<SettlementPeople
                  settlement={city}
                  onRaise={() => preview("Raise settlement")}
                />
              {:else if page === "divisions" && city.divisions}<SettlementDivisions
                  divisions={city.divisions}
                  stage={city.stage}
                  dark={false}
                  {tint}
                  onRaise={() => preview("Recruit division")}
                />
              {:else}<SettlementMayor mayor={MAYOR} settlement={city.name} />{/if}
            </div>
          {/if}
        </div>
      </div>
      <button class="totals" onclick={() => (page = "balance")}>
        <small>Per turn</small><Amounts amounts={city.balance.total} sign={1} />
      </button>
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
  .notice,
  aside {
    background: var(--color-navy);
    color: var(--color-ivory);
    box-shadow: var(--shadow-overlay);
  }
  .citytag,
  .notice,
  .tools button,
  .close,
  .totals,
  .mayor,
  small,
  .heading {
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
  .sky {
    position: relative;
    flex: none;
    height: clamp(110px, 17vh, 154px);
    background: linear-gradient(#6ab9cf, #ffdf9d 82%);
    overflow: hidden;
  }
  .sky svg,
  .shade {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .shade {
    background:
      linear-gradient(90deg, #0d2537f5, #102d4099 38%, transparent 71%),
      linear-gradient(0deg, #102d40ad, transparent 30%);
  }
  .colony {
    position: absolute;
    right: 19px;
    bottom: -29px;
  }
  .title {
    position: absolute;
    left: 19px;
    bottom: 18px;
  }
  small,
  nav button {
    font: 700 13px/1.1 var(--font-display);
    letter-spacing: 0.065em;
    text-transform: uppercase;
  }
  .title small,
  .mayor small {
    color: var(--color-signal);
  }
  h1 {
    font-size: clamp(36px, 3vw, 42px);
    line-height: 1;
    margin-top: 8px;
    font-weight: 700;
    text-transform: uppercase;
  }
  .close {
    position: absolute;
    top: 7px;
    right: 7px;
    background: #102d40c9;
    padding: 5px;
  }
  .mayor {
    padding: 0 16px;
    height: 61px;
    flex: none;
    border-top: 2px solid var(--color-amber);
    text-align: left;
    gap: 14px;
  }
  .mayor b {
    display: block;
    font-size: 19px;
    margin-top: 2px;
    line-height: 1;
  }
  .mayor > div:nth-child(2) {
    flex: 1;
  }
  .portrait {
    height: 68px;
    width: 60px;
    position: relative;
    top: -7px;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
    background: linear-gradient(#66b6c8, #193b50);
  }
  .contents {
    display: flex;
    flex: 1;
    min-height: 0;
    flex-direction: column;
    font-family: var(--font-sans);
    font-weight: 400;
  }
  nav {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    background: var(--color-surface-sunken);
    border-bottom: 1px solid var(--color-line);
  }
  nav button {
    display: grid;
    justify-items: center;
    gap: 5px;
    padding: 10px 0;
    font-size: 12px;
  }
  nav button[aria-pressed="true"],
  nav button:hover,
  .growth:hover {
    background: var(--color-surface-raised);
    color: var(--color-accent);
    box-shadow: inset 0 -3px var(--color-accent);
  }
  .scroller {
    overflow: auto;
    scrollbar-width: thin;
  }
  .growth {
    display: grid;
    width: 100%;
    padding: 12px 17px;
    gap: 8px;
    font: 700 18px/1 var(--font-display);
  }
  .growth strong {
    font-size: 22px;
  }
  .track {
    height: 5px;
    background: var(--color-line);
  }
  .track i {
    display: block;
    height: 100%;
    background: var(--color-accent);
  }
  .heading {
    justify-content: space-between;
    padding: 8px 17px;
    background: var(--color-surface-sunken);
    font: 700 19px/1 var(--font-display);
    text-transform: uppercase;
  }
  .heading small {
    color: var(--color-fg-muted);
  }
  .totals {
    justify-content: space-between;
    padding: 12px 15px;
    font-weight: 700;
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
  .mayor:hover,
  .totals:hover,
  .close:hover,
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
