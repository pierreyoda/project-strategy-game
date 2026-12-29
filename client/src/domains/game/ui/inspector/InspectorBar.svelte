<script lang="ts" module>
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { RESOURCE_NAMES, formatChange, formatQuantity } from "../../resources";
  import { DEPOSIT_LEVELS, TileVisibility } from "../../session/protocol";
  import { type SlotFigures, type SlotView, type TileDetails, isWater } from "../../state/tileDetails";
  import { type Choice, choicesOf } from "../building/choices";
  import Pips from "../building/Pips.svelte";
  import type { PreviewSupply } from "../building/supplyPreview";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import TileHex from "../tile/TileHex.svelte";
  import { depositText, ownershipColor, ownershipText } from "../tile/tileText";
  import BuildingChoices from "./BuildingChoices.svelte";
  import BuildingPart from "./BuildingPart.svelte";

  /** How many choices fit in the bar itself; any more open as a tray above it. */
  const CHOICES_IN_BAR = 3;

  /**
   * Whether the building part has anything to say: on water nothing can be built, which goes without saying,
   * and so does a rival's empty tile - or nobody's land in a scenario without outposts.
   */
  const hasBuildingPart = (details: TileDetails, slot: SlotView, viewer: number): boolean => {
    switch (slot.state) {
      case "foreign":
        return slot.building !== null;
      case "none":
        return (
          details.terrain === null ||
          (!isWater(details.terrain) && (details.owner?.nation === viewer || details.outpostSite !== null))
        );
      default:
        return true;
    }
  };
</script>

<script lang="ts">
  type InspectorBarProps = {
    details: TileDetails;
    slot: SlotView;
    figures?: SlotFigures;
    /** The nation being played: "yours", and whose orders these are. */
    viewer: number;
    /** The colour of the viewer's nation, for the marks of its buildings. */
    tint: number;
    chain?: ConceptChain;
    /** Why no order can be given, as the buttons' tooltip; `null` lets them be. */
    unavailable?: string | null;
    /** Order a building on the tile, by its template. */
    onBuild?: (template: string) => void;
    /** Have the settlement next to the tile lay a district out on it. */
    onDistrict?: () => void;
    /** Order the next level of the tile's building. */
    onUpgrade?: () => void;
    /** Switch the tile's building on, or off. */
    onSwitch?: (on: boolean) => void;
    /** Demolish the tile's building. */
    onDemolish?: () => void;
    /** Show on the map how far a node would carry supply, before it is ordered. */
    onPreview?: PreviewSupply;
    /** Open the settlement of the viewer's the tile goes with. */
    onOpen?: (settlement: number) => void;
    onClose: () => void;
  };
  const {
    details,
    slot,
    figures = {},
    viewer,
    tint,
    chain,
    unavailable = null,
    onBuild,
    onDistrict,
    onUpgrade,
    onSwitch,
    onDemolish,
    onPreview,
    onOpen,
    onClose,
  }: InspectorBarProps = $props();

  const ownership = $derived(ownershipText(details, viewer));
  const choices = $derived(
    slot.state === "free" || slot.state === "land" || slot.state === "open" ? choicesOf(figures) : [],
  );
  /** The settlement to open from here, if any. */
  const opens = $derived(onOpen ? details.ground : null);
  const inTray = $derived(choices.length > CHOICES_IN_BAR);

  const choose = ({ order }: Choice) => (order === "district" ? onDistrict?.() : onBuild?.(order.template));
</script>

{#snippet fact(label: string, value: string, tone = "")}
  <div class="flex flex-col gap-0.5">
    <span class="label">{label}</span>
    <b class={["font-display text-base leading-5 font-semibold whitespace-nowrap tabular-nums", tone]}>{value}</b>
  </div>
{/snippet}

<!--
  Everything known of the tile the player clicked, on one line along the bottom of the map, and the orders it
  takes: one click each, the map whole behind it.
-->
<div class="flex max-w-310 min-w-0 flex-col items-center gap-2">
  {#if inTray}
    <div class="ivory glass flex w-full flex-wrap items-center gap-2 p-2">
      <BuildingChoices {choices} {tint} {unavailable} onChoose={choose} {onPreview} />
    </div>
  {/if}

  <section
    class="bar glass ivory"
    class:built={slot.state === "built"}
    aria-label="Tile {details.coords.col}, {details.coords.row}"
  >
    <div class="part site">
      <TileHex {details} {tint} width={63} />
      <div class="flex min-w-0 flex-col gap-px">
        <div class="font-display text-[13px] font-bold tracking-widest text-signal uppercase">
          {#if slot.state === "built"}{details.terrainName} · <span class="sr-only">Tile</span>{:else}Tile{/if}
          {details.coords.col}, {details.coords.row}
          {#if details.visibility === TileVisibility.Fogged}
            · <ConceptTerm id="fog-of-war" text="as last seen" {chain} />
          {/if}
        </div>
        <h2
          class={[
            "m-0 font-display font-bold tracking-wide uppercase",
            slot.state === "built" && slot.building.name.length > 10 ? "text-lg leading-5" : "text-2xl leading-7",
          ]}
        >
          {#if slot.state === "built"}
            {slot.building.name} {["", "I", "II", "III"][slot.building.level] ?? slot.building.level}
          {:else}{details.terrainName}{/if}
        </h2>
        {#if ownership}
          <div class="flex items-center gap-1.5 text-[13px] text-ivory" title={ownership}>
            <i class="inline-block size-[9px] shrink-0 rounded-[2px]" style:background={ownershipColor(details)}></i>
            {#if slot.state === "built" && details.ground}
              <span class="sr-only">{ownership}</span><span aria-hidden="true">
                {details.ground.name}
              </span>
            {:else}{ownership}{/if}
          </div>
        {/if}
      </div>
    </div>

    {#if details.terrain !== null}
      <div class="part facts">
        {@render fact("Elevation", `${formatQuantity(details.elevation)} m`)}
        {#if details.movementCost !== undefined}
          {@render fact("Move", String(details.movementCost))}
        {/if}
        {#if details.defense !== undefined}
          {@render fact(
            "Defense",
            `${formatChange(Math.round(details.defense * 100))}%`,
            details.defense > 0 ? "text-success" : details.defense < 0 ? "text-danger" : "",
          )}
        {/if}
        {#if !isWater(details.terrain)}
          {@render fact(
            "Supply",
            details.supplied ? "In reach" : "Out of reach",
            details.supplied ? "" : "text-fg-muted",
          )}
        {/if}
        {#if details.road}
          {@render fact("Road", "½ point")}
        {/if}
      </div>
    {/if}

    {#if details.deposit}
      {@const deposit = details.deposit}
      <div class="part reserve">
        <Icon name={deposit.resource} size="lg" style="color: var(--color-resource-{deposit.resource})" />
        <div class="flex flex-col gap-px">
          <div class="flex items-center gap-2 font-medium whitespace-nowrap">
            <span>{RESOURCE_NAMES[deposit.resource]} <ConceptTerm id="deposit" text="deposit" {chain} /></span>
            {#if deposit.level !== undefined}
              <Pips count={deposit.level} of={DEPOSIT_LEVELS} label="Richness {deposit.level} of {DEPOSIT_LEVELS}" />
            {/if}
          </div>
          <div class="text-xs text-fg-subtle tabular-nums">{depositText(deposit)}</div>
        </div>
      </div>
    {/if}

    {#if hasBuildingPart(details, slot, viewer)}
      <div class={["part orders grow flex-wrap", !opens && "pr-9!"]}>
        <BuildingPart
          {details}
          {slot}
          {figures}
          {choices}
          {inTray}
          {tint}
          {chain}
          {unavailable}
          onChoose={choose}
          {onUpgrade}
          {onSwitch}
          {onDemolish}
          {onPreview}
        />
      </div>
    {:else if !opens}
      <!-- room for the close button, which the last part leaves by itself -->
      <div class="w-9 shrink-0"></div>
    {/if}

    {#if opens}
      <div class="part grow pr-11!">
        <Button size="sm" onclick={() => onOpen?.(opens.settlement)}>
          Open {opens.name}
          <Icon name="chevron-right" size="sm" />
        </Button>
      </div>
    {/if}

    <Button
      variant="ghost"
      size="sm"
      icon="close"
      class="absolute top-1 right-1"
      aria-label="Close"
      onclick={onClose}
    />
  </section>
</div>

<style>
  .glass {
    border: 1px solid var(--color-line);
    border-radius: var(--radius-cut-lg) 0;
    corner-shape: bevel;
    box-shadow: var(--shadow-overlay);
  }
  /* its parts are ruled apart on their left and top edges, the outer ones hidden under the bar's own: so
     that a bar too narrow for one line wraps with its rules where they should be */
  .bar {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    max-width: 100%;
    min-height: 92px;
    flex: none;
    overflow: hidden;
  }
  .part {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    margin: -1px 0 0 -1px;
    padding: 8px 12px;
    border-top: 1px solid var(--color-line);
    border-left: 1px solid var(--color-line);
  }
  /* its top rule carried on to the bar's end, past a row's last part */
  .part::after {
    position: absolute;
    top: -1px;
    left: 100%;
    width: 100vw;
    height: 1px;
    background: var(--color-line);
    content: "";
    pointer-events: none;
  }
  .facts {
    gap: 18px;
    flex-wrap: wrap;
  }
  .site {
    max-width: min(100%, 260px);
    overflow-wrap: anywhere;
  }
  .reserve {
    flex-wrap: wrap;
  }
  .built .site {
    max-width: 210px;
  }
  .built .orders {
    flex: 1 1 336px;
    justify-content: space-between;
  }
  .built .facts {
    gap: 10px;
  }
  .built .facts:has(> :nth-child(4)) {
    display: grid;
    grid-template-columns: repeat(3, auto);
    gap: 4px 8px;
  }
  .built .facts > :global(:nth-child(4)) {
    grid-column: span 2;
  }
  .built .reserve {
    max-width: 136px;
    font-size: 14px;
  }
  .built .reserve > div > div:first-child {
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
  }
  .built .reserve :global(> svg) {
    display: none;
  }
  .built .part {
    padding-inline: 9px;
  }
  .site {
    background: var(--color-navy);
    color: var(--color-ivory);
    border-right: 3px solid #198f9e;
    --color-fg-muted: var(--color-ivory);
    --color-accent: var(--color-signal);
    --color-line-strong: #57818e;
  }
  .label {
    font: 700 12px/16px var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--color-fg-subtle);
  }
</style>
