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
    <span class="portrait">
      <BuildingThumb
        sprite={building ? (buildingDrawing(building.sprite, building.level)?.sprite ?? null) : null}
        {tint}
        size={44}
        disabled={status?.idle}
      />
    </span>
    <span class="min-w-0 grow">
      <b class="block">{building?.name ?? (slot.state === "laying" ? "District" : "Free district")}</b>
      <span class="state text-fg-muted">
        {status?.badge?.text ??
          (slot.state === "construction" || slot.state === "laying"
            ? "Building"
            : building
              ? "Level " + building.level
              : "Vacant")}
      </span>
    </span>

    {#if slot.state === "construction" || slot.state === "laying"}
      <strong class="time">
        <small>Ready in</small><Icon name="turn" />{slot.turnsLeft}
        {slot.turnsLeft === 1 ? "turn" : "turns"}
      </strong>
    {:else if slot.state === "free"}
      <strong class="vacant"><small>Available</small><Icon name="plus" />Build</strong>
    {:else if status && !status.idle && !status.full && ((figures.power ?? 0) > 0 || Object.values(figures.output ?? {}).some(Boolean))}
      <strong>
        <small>Output</small>
        <Amounts amounts={figures.output} sign={1} />
        {#if (figures.power ?? 0) > 0}<Amounts amounts={{ electricity: figures.power }} sign={1} />{/if}
      </strong>
    {/if}
  </button>
{/each}

<style>
  button {
    display: flex;
    align-items: center;
    text-align: left;
    cursor: pointer;
    min-height: 46px;
    gap: 8px;
    margin: 0 7px 4px;
    width: calc(100% - 14px);
    overflow: hidden;
    background: #fffaed;
    border: 1px solid #d6c9ae;
    border-radius: 10px 0;
    corner-shape: bevel;
  }
  button:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }
  .portrait {
    display: grid;
    place-items: center;
    align-self: stretch;
    width: 54px;
    min-height: 44px;
    flex-shrink: 0;
    background: radial-gradient(#577c8a, #17384b);
    color: #ffd481;
    border-right: 2px solid #efb964;
  }
  .portrait > :global(div) {
    color: inherit;
    border: 0;
    background: transparent;
    overflow: visible;
  }
  .portrait :global(canvas) {
    scale: 1.04;
  }
  .state {
    font: 600 13px var(--font-display);
    letter-spacing: 0.02em;
  }
  b,
  strong {
    font: 700 15px/1.1 var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.015em;
    overflow-wrap: anywhere;
  }
  strong {
    display: flex;
    align-items: center;
    align-self: stretch;
    flex-wrap: wrap;
    justify-content: center;
    align-content: center;
    gap: 1px 5px;
    width: 92px;
    flex-shrink: 0;
    line-height: 16px;
    padding: 4px 6px;
    border-left: 1px solid #16344a1a;
    background: #d8ece1;
    color: #106453;
    font-variant-numeric: tabular-nums;
  }
  small {
    flex-basis: 100%;
    text-align: center;
    font: 700 10px/12px var(--font-display);
    letter-spacing: 0.11em;
  }
  .time {
    background: #f8e3b8;
    color: #784618;
    font-size: 13px;
  }
  .vacant {
    background: #d9e8ed;
    color: #184f67;
    font-size: 13px;
  }
  button[aria-pressed="true"] {
    background: linear-gradient(110deg, #fff1ce, #ffd084);
    box-shadow: inset -4px 0 #d99536;
    color: #142f40;
    border-color: #ce913e;
    --color-fg-muted: #775124;
    --color-resource-metals: #b4d9e3;
    --color-resource-electricity: #ffcd72;
  }
  button[aria-pressed="true"] strong {
    background: #17384b;
    color: #ffda90;
  }
  button[aria-pressed="false"]:hover {
    border-color: #168993;
    background: #e8f1e7;
  }
</style>
