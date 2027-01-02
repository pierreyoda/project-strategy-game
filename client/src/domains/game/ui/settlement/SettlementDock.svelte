<script lang="ts" module>
  import Badge from "../../../../shared/ui/Badge.svelte";

  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { SETTLEMENT_SPRITES, SETTLEMENT_STAGE_NAMES } from "../../../map/entities";
  import { formatChange, formatQuantity } from "../../resources";
  import type { SettlementPage } from "../../session/protocol";
  import type { SettlementView } from "../../state/settlement";
  import type { TileView } from "../../state/tileDetails";
  import Amounts from "../building/Amounts.svelte";
  import DistrictList from "./DistrictList.svelte";
  import type { PreviewSupply } from "../building/supplyPreview";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import LeaderPortrait from "../leaders/LeaderPortrait.svelte";

  import SettlementBalance from "./SettlementBalance.svelte";
  import SettlementDivisions from "./SettlementDivisions.svelte";
  import SettlementLasting from "./SettlementLasting.svelte";
  import SettlementMayor from "./SettlementMayor.svelte";
  import DistrictUpgrade from "./DistrictUpgrade.svelte";
  import SettlementPeople from "./SettlementPeople.svelte";
  import SettlementRing from "./SettlementRing.svelte";
  import { districtsText, tileLabel } from "./settlementText";
  import TileInHand from "./TileInHand.svelte";

  /**
   * The sides of a settlement, one entry of the rail each. A later one joins with its feature: no entry
   * stands empty or locked before that.
   */
  const SECTIONS = [
    { id: "districts", name: "Districts", icon: "district" },
    { id: "people", name: "People", icon: "population" },
    { id: "balance", name: "Balance", icon: "balance" },
    { id: "divisions", name: "Divisions", icon: "division" },
  ] as const satisfies readonly { id: SettlementPage; name: string; icon: IconName }[];
</script>

<script lang="ts">
  type SettlementDockProps = {
    settlement: SettlementView;
    seed?: number;
    inspecting?: boolean;
    /** Which of its tiles is in hand. */
    inHand: TileView;
    /** The side of it that is shown. */
    section?: SettlementPage;
    /** The map's ground under its tiles, `null` until it is pictured. */
    picture: HTMLCanvasElement | null;
    /** The nation being played. */
    viewer: number;
    /** The colour of that nation, for its flag and the marks of its buildings. */
    tint: number;
    chain?: ConceptChain;
    /** Why no order can be given, as the buttons' tooltip; `null` lets them be. */
    unavailable?: string | null;
    onPick: (tile: number) => void;
    onBuild: (template: string) => void;
    onDistrict: () => void;
    onUpgrade: () => void;
    onSwitch: (on: boolean) => void;
    onDemolish: () => void;
    /** Raise the settlement to its next level. */
    onRaise: () => void;
    /** Have the settlement raise a division, by its template. */
    onDivision: (template: string) => void;
    /** Show on the map how far a node would carry supply, before it is ordered. */
    onPreview?: PreviewSupply;
    /** Bring the camera to the settlement. */
    onLocate: () => void;
    onClose: () => void;
  };
  let {
    settlement,
    seed = 0,
    inspecting = false,
    inHand,
    section = $bindable("districts"),
    picture,
    viewer,
    tint,
    chain,
    unavailable = null,
    onPick,
    onBuild,
    onDistrict,
    onUpgrade,
    onSwitch,
    onDemolish,
    onRaise,
    onDivision,
    onPreview,
    onLocate,
    onClose,
  }: SettlementDockProps = $props();

  const inHandIndex = $derived(inHand.details.index);
  const next = $derived(settlement.raise?.next);
  const sections = $derived(SECTIONS.filter(({ id }) => id !== "divisions" || settlement.divisions !== null));
</script>

<section class="dock chamfer" aria-label={settlement.name}>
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
      <EntityPortrait sprite={SETTLEMENT_SPRITES[settlement.stage]} {tint} width={148} height={171} />
    </div>
    <div class="shade"></div>
    <button
      class="title"
      title={settlement.name}
      aria-label="Centre the camera on {settlement.name}"
      onclick={onLocate}
    >
      <small>
        <Icon name="territory" size="sm" />
        {#if settlement.capital}Capital ·
        {/if}{SETTLEMENT_STAGE_NAMES[settlement.stage]}
      </small>
      <span class="name" class:long={settlement.name.length > 9}>{settlement.name}</span>
      {#if settlement.dark}<Badge tone="danger" size="sm">No power</Badge>{/if}
    </button>
    <button class="close" aria-label="Close settlement" onclick={onClose}>
      <Icon name="close" />
    </button>
  </div>
  {#if settlement.mayor}<button
      class="mayor"
      aria-label="Mayor"
      title={settlement.mayor.name}
      aria-pressed={section === "mayor"}
      onclick={() => (section = "mayor")}
    >
      <div class="portrait"><LeaderPortrait {seed} leader={settlement.mayor} {tint} /></div>
      <div><small>Mayor</small><b>{settlement.mayor.name}</b></div>
      <Icon name="chevron-right" />
    </button>
  {/if}
  <SettlementLasting lasting={settlement.lasting} />
  <div class="ivory contents">
    <nav aria-label="Sections">
      {#each sections as { id, name, icon } (id)}
        <button type="button" aria-pressed={section === id} onclick={() => (section = id)}>
          <Icon name={icon} size="lg" />
          {name}
        </button>
      {/each}
    </nav>

    <div class="scroller">
      {#if section === "districts"}
        <button class="growth" onclick={() => (section = "people")}>
          <span class="flex items-center gap-2">
            <Icon name="population" size="lg" /><strong>{formatQuantity(settlement.people.count)}</strong><span
              class:text-success={settlement.people.change > 0}
              class:text-danger={settlement.people.change < 0}
            >
              {formatChange(settlement.people.change)}
            </span>{#if next}<small class="ml-auto">
                {SETTLEMENT_STAGE_NAMES[next.stage]} · {formatQuantity(next.people)}
              </small>{/if}
          </span>
          {#if next && next.people > 0}<span class="track">
              <i style:width={Math.min(100, (100 * settlement.people.count) / next.people) + "%"}></i>
            </span>{/if}
        </button>

        {#key settlement.id}
          <DistrictUpgrade {settlement} {tint} {unavailable} {onRaise} />
        {/key}

        <details class="ring">
          <summary class="heading" title="Show the settlement ring">
            <span>Districts</span><small>
              {districtsText(settlement.districts)}<Icon name="chevron-down" size="sm" />
            </small>
          </summary>
          {#if settlement.districts.moreAt !== null}
            <p class="px-4 py-2 text-sm">
              One more district from {formatQuantity(settlement.districts.moreAt)} people.
            </p>
          {/if}
          <div class="ring-map grid place-items-center">
            <SettlementRing
              ring={settlement.ring}
              rings={settlement.rings}
              {picture}
              inHand={inHandIndex}
              {tint}
              {onPick}
            />
          </div>
          <div class="selection" aria-live="polite">{tileLabel(inHand)}</div>
        </details>
        <DistrictList ring={settlement.ring} selected={inHandIndex} {tint} {onPick} />
        {#key inHandIndex}
          <details class="orders" open={!inspecting || inHand.slot.state === "settlement"}>
            <summary>Tile details & orders</summary>
            <div class="px-2 pb-2">
              <TileInHand
                tile={inHand}
                {viewer}
                {tint}
                {chain}
                {unavailable}
                {onBuild}
                {onDistrict}
                {onUpgrade}
                {onSwitch}
                {onDemolish}
                {onRaise}
                {onPreview}
              />
            </div>
          </details>
        {/key}
      {:else if section === "balance"}
        {#key settlement.id}<SettlementBalance {settlement} {tint} />{/key}
      {:else if section === "divisions" && settlement.divisions}
        <SettlementDivisions
          divisions={settlement.divisions}
          stage={settlement.level.stage}
          dark={settlement.dark}
          {tint}
          {chain}
          {unavailable}
          onRaise={onDivision}
        />
      {:else if section === "mayor" && settlement.mayor}
        <SettlementMayor mayor={settlement.mayor} settlement={settlement.name} {chain} {seed} {tint} />
      {:else}
        <SettlementPeople {settlement} {tint} {chain} {unavailable} {onRaise} />
      {/if}
    </div>
  </div>
  <button class="totals" type="button" onclick={() => (section = "balance")}>
    <small>Per turn</small>
    {#if Object.values(settlement.balance.total).some(Boolean)}
      <Amounts amounts={settlement.balance.total} sign={1} />
    {:else}Even{/if}
  </button>
</section>

<style>
  .dock {
    display: flex;
    flex-direction: column;
    width: var(--spacing-dock);
    max-width: 100%;
    height: 100%;
    max-height: 820px;
    overflow: hidden;
    border-radius: 16px 0;
    color: var(--color-ivory);
    box-shadow: 0 6px 20px #102d4059;
    font: 600 16px/1.5 var(--font-display);
    border: 1px solid #142d40;
    position: relative;
    background: #112c40;
    --color-resource-credits: #ffcf80;
    --color-resource-metals: #c6e4ec;
  }
  button,
  summary {
    cursor: pointer;
    transition:
      background 0.16s,
      color 0.16s;
  }
  .totals,
  .mayor,
  .close,
  small,
  .heading {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .heading small {
    text-align: right;
    font-size: 12px;
    letter-spacing: 0.04em;
    color: #ffda90;
  }
  .ring[open] {
    background: #18374b;
    border-bottom: 2px solid #eabb73;
  }
  .ring[open] .heading {
    border-bottom: 1px solid #ffca76;
  }
  .ring p {
    padding: 4px 10px;
    text-align: center;
    background: #ffedc7;
    color: #714922;
    font: 600 13px/17px var(--font-display);
  }
  .ring-map {
    position: relative;
    padding: 7px 0;
    zoom: 0.74;
    background:
      repeating-radial-gradient(circle, #ffffff14 0 1px, transparent 1px 24px),
      radial-gradient(ellipse, #49788b, #16384c 78%);
  }
  .ring-map:before {
    content: "";
    position: absolute;
    inset: 10px;
    pointer-events: none;
    background:
      linear-gradient(#ffda90, #ffda90) left top/20px 2px,
      linear-gradient(#ffda90, #ffda90) left top/2px 20px,
      linear-gradient(#ffda90, #ffda90) right bottom/20px 2px,
      linear-gradient(#ffda90, #ffda90) right bottom/2px 20px;
    background-repeat: no-repeat;
    opacity: 0.65;
  }
  .selection {
    display: block;
    text-align: center;
    padding: 5px 16px;
    background: linear-gradient(110deg, #ffdf9a, #ffca76);
    border-top: 1px solid #ffffff26;
    color: #152f41;
    text-transform: uppercase;
    letter-spacing: 0.055em;
    font: 700 13px/16px var(--font-display);
    margin: 0 auto 6px;
    width: fit-content;
    border-radius: 9px 0;
    corner-shape: bevel;
    overflow-wrap: anywhere;
  }
  .ring[open] .heading :global(svg) {
    transform: rotate(180deg);
  }
  .totals:hover,
  .close:hover {
    background: var(--color-surface-overlay);
  }
  .title:hover .name {
    color: var(--color-amber);
  }
  .sky {
    position: relative;
    flex: none;
    overflow: hidden;
    height: clamp(100px, 13vh, 118px);
    background: linear-gradient(#5092a9, #fbd994 85%);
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
    bottom: -23px;
    right: 13px;
    transform: scale(0.77);
    transform-origin: center bottom;
  }
  .title {
    text-align: left;
    max-width: calc(100% - 68px);
    position: absolute;
    left: 16px;
    bottom: 16px;
  }
  small,
  nav button {
    font: 700 13px/1.1 var(--font-display);
    letter-spacing: 0.065em;
    text-transform: uppercase;
  }

  .name {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    line-height: 1;
    font-weight: 700;
    text-transform: uppercase;
    font-size: 34px;
    letter-spacing: 0.025em;
    margin-top: 5px;
  }
  .name.long {
    text-shadow: 0 1px 5px var(--color-navy);
    font-size: 24px;
  }
  .close {
    position: absolute;
    top: 7px;
    right: 7px;
    background: #102d40c9;
    padding: 5px;
    border-radius: 7px 0;
    corner-shape: bevel;
  }
  .mayor {
    flex: none;

    text-align: left;
    height: 46px;
    gap: 11px;
    padding: 0 14px;
    background: #fff5da;
    color: #152f41;
    border-top: 3px solid #ffca76;
    border-bottom: 1px solid #d5c7a8;
  }
  .mayor b {
    overflow-wrap: anywhere;
    display: block;

    line-height: 1;
    font-size: 18px;
    margin: 0;
  }
  .mayor > div:nth-child(2) {
    flex: 1;
  }
  .portrait {
    position: relative;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
    background: linear-gradient(#66b6c8, #193b50);
    width: 48px;
    height: 55px;
    top: -6px;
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
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    background: #112b3c;
    color: #b5d8e0;
    padding: 0 6px 5px;
    gap: 3px;
    border: 0;
  }
  nav button {
    display: grid;
    justify-items: center;
    gap: 3px;
    padding: 6px 0;
    font-size: 11px;
    border-radius: 8px 0;
    corner-shape: bevel;
  }
  nav button:hover,
  .growth:hover {
    background: var(--color-surface-raised);
    color: var(--color-accent);
    box-shadow: inset 0 -3px var(--color-accent);
  }
  .scroller {
    overscroll-behavior: contain;
    overflow: auto;
    scrollbar-width: thin;
  }
  .growth {
    display: grid;
    width: 100%;
    font: 700 18px/1 var(--font-display);
    background: linear-gradient(115deg, #fff8e6 34%, #f3d599);
    gap: 5px;
    padding: 6px 12px;
  }
  .growth strong {
    font-size: 22px;
  }
  .track {
    background: #d4be91;
    height: 5px;
    border-radius: 4px 0;
    overflow: hidden;
  }
  .track i {
    display: block;
    height: 100%;
    background: linear-gradient(90deg, #0d7782, #50b8ad);
  }
  .heading {
    justify-content: space-between;
    padding: 6px 11px;
    background: #17384b;
    border-bottom: 3px solid #ffca76;
    gap: 6px;
    cursor: pointer;
    color: #fff4d8;
    font: 700 16px/1 var(--font-display);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .totals {
    flex-wrap: wrap;
    justify-content: space-between;
    padding: 7px 14px;
    border-top: 2px solid #ffca76;
    font-size: 16px;
    gap: 6px;
    font-weight: 700;
  }

  @media (width<1080px) {
    .dock {
      width: 308px;
    }
  }
  @media (max-height: 700px) {
    .colony {
      transform: scale(0.7);
    }
  }
  .title small {
    color: #ffda95;
    font-size: 12px;
  }
  .mayor small {
    font-size: 11px;
    letter-spacing: 0.12em;
    color: #136b7d;
  }
  .portrait :global(canvas) {
    width: 100% !important;
    height: 100% !important;
  }
  nav button[aria-pressed="true"] {
    background: #ffca76;
    box-shadow: none;
    color: #122f41;
  }
  .totals small {
    color: #ffda95;
    font-size: 11px;
  }

  .mayor:hover,
  .mayor[aria-pressed="true"] {
    background: #f8dfaf;
  }
  .ring {
    margin-bottom: 6px;
  }
  .growth small {
    font-size: 13px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .growth:hover .track i {
    background: #126c7a;
  }
  .ring .heading:hover {
    background: #29576a;
  }
  .orders > summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: #eaddc1;
    color: #19394d;
    padding: 6px 12px;
    font: 700 14px var(--font-display);
    letter-spacing: 0.07em;
    margin: 2px 0 8px;
    list-style: none;
    cursor: pointer;
    text-transform: uppercase;
  }
  .orders > summary:after {
    content: "";
    width: 8px;
    height: 8px;
    border: solid currentColor;
    border-width: 0 2px 2px 0;
    transform: rotate(45deg);
    margin-right: 4px;
  }
  .orders[open] > summary {
    margin-bottom: 0;
    border-bottom: 3px solid #ffca76;
    background: #19394d;
    color: #ffda90;
  }
  .orders[open] > summary:after {
    transform: rotate(225deg);
  }
</style>
