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
    display: flex;
    align-items: center;
    text-align: left;

    cursor: pointer;
    min-height: 48px;
    padding: 1px 9px;
    gap: 8px;
    width: calc(100% - 16px);
    margin: 0 8px 4px;
    border: 1px solid #d4c7aa;
    background: #fff9e9;
    border-radius: 10px 0;
    corner-shape: bevel;
  }

  button:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }
  b,
  strong {
    font: 700 16px/1.1 var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.015em;
  }
  strong {
    font-size: 15px;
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
  strong:not(:empty) {
    background: #e2eee2;
    padding: 3px 6px;
    border-radius: 6px 0;
    corner-shape: bevel;
  }
  button[aria-pressed="true"] strong:not(:empty) {
    background: #102f41;
    color: #aff2e4;
  }
  button[aria-pressed="false"]:hover {
    border-color: #168993;
    background: #e8f1e7;
  }
  button[aria-pressed="true"] {
    background: linear-gradient(105deg, #26536a, #15374c);
    color: #fff3d4;
    box-shadow: inset 4px 0 #ffbf62;
    --color-fg-muted: #b4d9e3;
    --color-accent: #91e4d7;
    --color-resource-metals: #b4d9e3;
    --color-resource-electricity: #ffcd72;
    border-color: #153349;
  }
</style>
