<script lang="ts" module>
  import Badge from "../../../../shared/ui/Badge.svelte";
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import { SETTLEMENT_STAGE_NAMES } from "../../../map/entities";
  import { formatQuantity } from "../../resources";
  import type { SettlementPage } from "../../session/protocol";
  import type { SettlementView } from "../../state/settlement";
  import type { TileView } from "../../state/tileDetails";
  import Changes from "../building/Changes.svelte";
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
    { id: "balance", name: "Balance", icon: "balance" },
    { id: "people", name: "People", icon: "population" },
    { id: "divisions", name: "Divisions", icon: "division" },
  ] as const satisfies readonly { id: SettlementPage; name: string; icon: IconName }[];
</script>

<script lang="ts">
  type SettlementDockProps = {
    settlement: SettlementView;
    seed?: number;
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
  const electricity = $derived(settlement.balance.total.electricity ?? 0);
  const stored = $derived({ ...settlement.balance.total, electricity: 0 });
  const moves = $derived(Object.values(stored).some((change) => change !== 0));
  const sections = $derived(SECTIONS.filter(({ id }) => id !== "divisions" || settlement.divisions !== null));
</script>

{#snippet fact(name: string)}
  <span class="font-display text-2xs font-semibold tracking-widest text-fg-subtle uppercase">{name}</span>
{/snippet}

<!--
  One of the viewer's settlements, along the left edge for as long as it is open: the map beside it stays in use,
  and so do the turns.
-->
<section class="dock" aria-label={settlement.name}>
  <header>
    <i class="flag" style:background={cssColor(tint)}></i>
    <h2 class="m-0 truncate font-display text-[22px] leading-[26px] font-bold tracking-wide uppercase">
      {settlement.name}
    </h2>
    <Badge tone="accent" size="sm">{SETTLEMENT_STAGE_NAMES[settlement.stage]}</Badge>
    {#if settlement.capital}<Badge size="sm">Capital</Badge>{/if}
    {#if settlement.dark}<Badge tone="danger" size="sm">No power</Badge>{/if}
    <div class="ml-auto flex">
      <Button
        variant="ghost"
        size="sm"
        icon="locate"
        aria-label="Centre the camera on {settlement.name}"
        onclick={onLocate}
      />
      <Button variant="ghost" size="sm" icon="close" aria-label="Close" onclick={onClose} />
    </div>
  </header>

  <div class="flex min-h-0 grow">
    <nav aria-label="Sections">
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
      {#each sections as { id, name, icon } (id)}
        <button type="button" aria-pressed={section === id} onclick={() => (section = id)}>
          <Icon name={icon} size="lg" />
          {name}
        </button>
      {/each}
    </nav>

    <div class="flex min-w-0 grow flex-col gap-3 overflow-y-auto px-4 py-3.5">
      {#if section === "districts"}
        <SettlementRing
          ring={settlement.ring}
          rings={settlement.rings}
          {picture}
          inHand={inHandIndex}
          {tint}
          {onPick}
        />
        <div class="flex flex-wrap justify-between gap-x-3 gap-y-1.5 border-b border-line pb-3">
          <div class="flex flex-col gap-px">
            {@render fact("Districts")}
            <b class="figures">{districtsText(settlement.districts)}</b>
          </div>
          <div class="flex flex-col gap-px">
            {@render fact("Each turn")}
            <span class="figures">
              {#if moves}<Changes changes={stored} />{:else}<span class="text-fg-muted">Nothing</span>{/if}
            </span>
          </div>
          <div class="flex flex-col gap-px">
            {@render fact("Electricity")}
            <span class="figures">
              {#if electricity === 0}<span class="text-fg-muted">Even</span>{:else}<Changes
                  changes={{ electricity }}
                />{/if}
            </span>
          </div>
          {#if settlement.districts.moreAt !== null}
            <p class="m-0 w-full text-[13px] leading-[18px] text-fg-muted tabular-nums">
              One more district from {formatQuantity(settlement.districts.moreAt)} people.
            </p>
          {/if}
        </div>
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
      {:else if section === "balance"}
        <SettlementBalance balance={settlement.balance} />
      {:else if section === "mayor" && settlement.mayor}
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
        <SettlementPeople {settlement} {chain} {unavailable} {onRaise} />
      {/if}
    </div>
  </div>
</section>

<style>
  .dock {
    display: flex;
    flex-direction: column;
    width: 441px;
    max-width: 100%;
    height: 100%;
    border-right: 1px solid var(--color-line-strong);
    background: var(--color-surface);
    box-shadow: var(--shadow-overlay);
  }
  header {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    height: 52px;
    padding: 0 8px 0 16px;
    border-bottom: 1px solid var(--color-line);
  }
  .flag {
    flex: none;
    width: 10px;
    height: 20px;
    border-radius: var(--radius-cut-sm) 0;
    corner-shape: bevel;
  }
  nav {
    display: flex;
    flex: none;
    flex-direction: column;
    width: 72px;
    padding: 8px 0;
    overflow-y: auto;
    border-right: 1px solid var(--color-line);
    background: var(--color-surface-sunken);
  }
  nav button {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 5px;
    height: 60px;
    color: var(--color-fg-muted);
    font: 600 12px/1 var(--font-display);
    letter-spacing: 0.04em;
    text-transform: uppercase;
    cursor: pointer;
  }
  nav .portrait {
    height: 75px;
    flex: none;
    padding-bottom: 6px;
  }
  nav button:hover {
    background: var(--color-surface-raised);
    color: var(--color-fg);
  }
  nav button[aria-pressed="true"] {
    background: var(--color-surface);
    box-shadow: inset 3px 0 0 var(--color-accent);
    color: var(--color-accent);
  }
  nav button:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }
  .figures {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 10px;
    font: 600 16px/20px var(--font-display);
    font-variant-numeric: tabular-nums;
  }
</style>
