<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { buildingDrawing } from "../../../map/entities";
  import type { RingTile } from "../../state/settlement";
  import { buildingStatus } from "../building/buildingStatus";
  import Amounts from "../building/Amounts.svelte";
  import BuildingThumb from "../building/BuildingThumb.svelte";
  import { tileLabel } from "./settlementText";

  const {
    ring,
    selected,
    tint,
    onPick,
  }: { ring: readonly RingTile[]; selected: number; tint: number; onPick: (index: number) => void } = $props();
  const rank = ({ slot }: RingTile) => (slot.state === "built" ? 0 : slot.state === "free" ? 2 : 1);
  const districts = $derived(
    ring
      .filter(
        ({ details, slot }) =>
          (details.district || (details.building && !details.building.outpost)) && slot.state !== "foreign",
      )
      .sort((a, b) => rank(a) - rank(b)),
  );
</script>

{#each districts as tile (tile.details.index)}
  {@const { slot, details, figures } = tile}
  {@const building = details.building}
  {@const status = slot.state === "built" ? buildingStatus(slot.building, figures) : null}
  <button
    type="button"
    aria-pressed={selected === details.index}
    aria-label={tileLabel(tile) + ", tile " + details.coords.col + ", " + details.coords.row}
    onclick={() => onPick(details.index)}
  >
    <BuildingThumb
      sprite={building ? (buildingDrawing(building.sprite, building.level)?.sprite ?? null) : null}
      {tint}
      size={44}
      disabled={status?.idle}
    />
    <span class="min-w-0 grow">
      <b class="block truncate">{building?.name ?? (slot.state === "laying" ? "District" : "Free district")}</b>
      <span class="text-[13px] text-fg-muted">
        {status?.badge?.text ??
          (slot.state === "construction" || slot.state === "laying"
            ? "Building"
            : building
              ? "Level " + building.level
              : "Vacant")}
      </span>
    </span>
    <strong>
      {#if slot.state === "construction" || slot.state === "laying"}<Icon name="turn" />{slot.turnsLeft}
        {slot.turnsLeft === 1 ? "turn" : "turns"}
      {:else if slot.state === "free"}<Icon name="plus" />Build
      {:else if status && !status.idle && !status.full}
        <Amounts amounts={figures.output} sign={1} />
        {#if (figures.power ?? 0) > 0}<Amounts amounts={{ electricity: figures.power }} sign={1} />{/if}
      {/if}
    </strong>
    <Icon name="chevron-right" size="sm" />
  </button>
{/each}

<style>
  button {
    width: 100%;
    display: flex;
    align-items: center;
    text-align: left;
    gap: 12px;
    padding: 4px 15px;
    min-height: clamp(52px, 7vh, 69px);
    border-bottom: 1px solid var(--color-line);
    cursor: pointer;
  }
  button:hover,
  button[aria-pressed="true"] {
    background: #d6e8df;
    box-shadow: inset 4px 0 #107f92;
  }
  button:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }
  b,
  strong {
    font: 700 18px/1.1 var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.015em;
  }
  strong {
    font-size: 16px;
    display: flex;
    align-items: center;
    gap: 5px;
    color: var(--color-accent);
    flex-wrap: wrap;
    max-width: 40%;
  }
  button :global(> div) {
    border: 0;
    background: transparent;
  }
</style>
