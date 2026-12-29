<script lang="ts" module>
  import Badge from "../../../../shared/ui/Badge.svelte";
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { SETTLEMENT_SPRITES, SETTLEMENT_STAGE_NAMES } from "../../../map/entities";
  import { formatQuantity } from "../../resources";
  import type { SettlementPage } from "../../session/protocol";
  import type { SettlementView } from "../../state/settlement";
  import type { TileView } from "../../state/tileDetails";
  import Amounts from "../building/Amounts.svelte";
  import DistrictList from "./DistrictList.svelte";
  import type { PreviewSupply } from "../building/supplyPreview";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import LeaderPortrait from "../leaders/LeaderPortrait.svelte";
  import { cssColor } from "../tile/tileText";
  import SettlementBalance from "./SettlementBalance.svelte";
  import SettlementDivisions from "./SettlementDivisions.svelte";
  import SettlementMayor from "./SettlementMayor.svelte";
  import SettlementPeople from "./SettlementPeople.svelte";
  import SettlementRing from "./SettlementRing.svelte";
  import { districtsText } from "./settlementText";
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
  const sections = $derived(SECTIONS.filter(({ id }) => id !== "divisions" || settlement.divisions !== null));
</script>

<section class="dock" aria-label={settlement.name}>
  <header>
    {#if settlement.mayor}
      <button
        type="button"
        class="portrait"
        aria-label="Mayor"
        title={settlement.mayor.name}
        aria-pressed={section === "mayor"}
        onclick={() => (section = "mayor")}
      >
        <LeaderPortrait {seed} leader={settlement.mayor} {tint} />
      </button>
    {/if}

    <div class="min-w-0 grow">
      <div
        class="flex flex-wrap items-center gap-1 font-display text-[13px] font-bold tracking-widest text-signal uppercase"
      >
        <Icon name="territory" size="sm" style={"color:" + cssColor(tint)} />
        {#if settlement.capital}Capital /
        {/if}{SETTLEMENT_STAGE_NAMES[settlement.stage]}
        {#if settlement.dark}<Badge tone="danger" size="sm">No power</Badge>{/if}
      </div>
      <h2 class="truncate" title={settlement.name}>{settlement.name}</h2>
    </div>
    <div class="flex flex-col">
      <Button variant="ghost" size="sm" icon="close" aria-label="Close" onclick={onClose} />
      <Button
        variant="ghost"
        size="sm"
        icon="locate"
        aria-label="Centre the camera on {settlement.name}"
        onclick={onLocate}
      />
    </div>
  </header>
  <nav class="ivory" aria-label="Sections">
    {#each sections as { id, name, icon } (id)}
      <button type="button" aria-pressed={section === id} onclick={() => (section = id)}>
        <Icon name={icon} size="lg" />
        {name}
      </button>
    {/each}
  </nav>

  <div class="ivory body">
    {#if section === "districts"}
      <div class="illustration">
        <span aria-hidden="true">✦<br />N</span>
        <div class:single={settlement.rings === 1}>
          <SettlementRing
            ring={settlement.ring}
            rings={settlement.rings}
            {picture}
            inHand={inHandIndex}
            {tint}
            {onPick}
          />
        </div>
      </div>
      <div class="strip">
        <b>Districts</b>
        {districtsText(settlement.districts)}
        {#if settlement.districts.moreAt !== null}
          <p class="text-[13px]">One more district from {formatQuantity(settlement.districts.moreAt)} people.</p>
        {/if}
      </div>
      <DistrictList ring={settlement.ring} selected={inHandIndex} {tint} {onPick} />
      {#key inHandIndex}
        <details open={!inspecting || inHand.slot.state === "settlement"}>
          <summary class="cursor-pointer px-4 py-2 font-display text-sm font-bold tracking-wider text-accent uppercase">
            Tile details & orders
          </summary>
          <div class="flex flex-col gap-3 px-4 pb-4">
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
    {:else}
      <div class="flex flex-col gap-3 px-4 py-3.5">
        {#if section === "balance"}
          <SettlementBalance balance={settlement.balance} />
        {:else if section === "mayor" && settlement.mayor}
          <div class="mayor"><LeaderPortrait {seed} leader={settlement.mayor} {tint} /></div>
          <SettlementMayor mayor={settlement.mayor} settlement={settlement.name} {chain} />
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
        {:else}
          <div class="illustration -mx-4 -mt-3.5">
            <EntityPortrait sprite={SETTLEMENT_SPRITES[settlement.stage]} {tint} width={190} height={219} />
          </div>
          <SettlementPeople {settlement} {chain} {unavailable} {onRaise} />
        {/if}
      </div>
    {/if}
  </div>
  <button class="yield" type="button" onclick={() => (section = "balance")}>
    <span>Per turn</span>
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
    max-height: 809px;
    border-radius: 16px 0;
    corner-shape: bevel;
    overflow: hidden;
    box-shadow: var(--shadow-overlay);
    background: var(--color-navy);
  }
  header {
    display: flex;
    flex: none;
    align-items: center;
    gap: 12px;
    min-height: 94px;
    padding: 0 10px 0 16px;
    background: linear-gradient(112deg, #22627b, #132f44 70%);
    border-bottom: 3px solid var(--color-amber);
  }
  h2 {
    font: 700 36px/1 var(--font-display);
    margin-top: 6px;
    letter-spacing: 0.025em;
    text-transform: uppercase;
  }
  .mayor {
    display: grid;
    place-items: center;
    min-height: 220px;
    background: radial-gradient(#85c9c7, #15374a);
    overflow: hidden;
  }
  .mayor :global(canvas) {
    transform: scale(3);
  }
  .portrait {
    align-self: flex-end;
    height: 86px;
    width: 75px;
    flex: none;
    display: grid;
    align-items: end;
    justify-items: center;
    cursor: pointer;
  }
  .portrait :global(canvas) {
    transform-origin: bottom;
    transform: scale(1.24);
  }
  .portrait[aria-pressed="true"] {
    background: #ffffff18;
  }
  nav {
    display: flex;
    flex: none;
    background: var(--color-surface-sunken);
    border-bottom: 1px solid var(--color-line);
  }
  nav button {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    gap: 5px;
    height: 59px;
    font: 700 13px/1 var(--font-display);
    letter-spacing: 0.045em;
    text-transform: uppercase;
    color: var(--color-fg-muted);
    cursor: pointer;
  }
  nav button:hover,
  nav button[aria-pressed="true"] {
    background: var(--color-surface-raised);
    color: var(--color-accent);
    box-shadow: inset 0 -3px #1495a9;
  }
  button:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -3px;
  }
  .body {
    min-height: 0;
    flex: 1;
    overflow: auto;
    background: linear-gradient(95deg, #fff8e6, #f9efd6);
  }
  .illustration {
    position: relative;
    display: grid;
    place-items: center;
    min-height: 228px;
    background:
      radial-gradient(ellipse at center, #fbf3d9 35%, transparent 90%),
      repeating-radial-gradient(ellipse at 115% 127%, transparent 0 9px, #9b815135 10px, transparent 11px 15px), #eddfbe;
  }
  .illustration > span {
    position: absolute;
    top: 14px;
    right: 18px;
    text-align: center;
    color: #825b30;
    font: 700 13px var(--font-display);
  }
  .single {
    zoom: 0.8;
  }
  .strip {
    padding: 9px 16px;
    background: #e6d9bb;
    border-block: 1px solid var(--color-line);
    font-size: 14px;
  }
  .strip b {
    margin-right: 12px;
    font: 700 16px var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.045em;
  }
  .yield {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    flex: none;
    flex-wrap: wrap;
    min-height: 46px;
    padding: 6px 13px;
    cursor: pointer;
    font: 700 16px/1 var(--font-display);
  }
  .yield > span {
    font-size: 12px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .yield :global(span.inline-flex) {
    flex-direction: row-reverse;
  }
</style>
