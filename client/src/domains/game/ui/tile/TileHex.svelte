<script lang="ts">
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { DISTRICT_SPRITE, SETTLEMENT_SPRITES, buildingDrawing } from "../../../map/entities";
  import { TERRAIN_COLORS } from "../../../map/terrain";
  import { BuildingState } from "../../session/protocol";
  import { isDisabled } from "../../state/buildings";
  import type { TileDetails } from "../../state/tileDetails";
  import { cssColor } from "./tileText";

  type TileHexProps = {
    details: TileDetails;
    /** The colour of the marks of what stands on a tile nobody owns. */
    tint: number;
    /** Width on the page, in CSS pixels; the hexagon's own proportions make the height. */
    width: number;
  };
  const { details, tint, width }: TileHexProps = $props();

  const sprite = $derived.by(() => {
    if (details.settlement) {
      return SETTLEMENT_SPRITES[details.settlement.stage];
    }
    if (details.building) {
      return buildingDrawing(details.building.sprite, details.building.level)?.sprite ?? null;
    }
    return details.district && !details.district.works ? DISTRICT_SPRITE : null;
  });
  const rising = $derived(((details.building?.state ?? 0) & BuildingState.UnderConstruction) !== 0);
</script>

<!-- A tile as a small hexagon: its ground's colour, and what stands on it. -->
<div class="relative shrink-0" style:width="{width}px" style:height="{width * 1.155}px" aria-hidden="true">
  <svg class="absolute inset-0 size-full" viewBox="0 0 100 115.5" preserveAspectRatio="none">
    <polygon
      points="50,2 98,29.5 98,86 50,113.5 2,86 2,29.5"
      fill={details.terrain === null ? "var(--color-surface-sunken)" : cssColor(TERRAIN_COLORS[details.terrain])}
      stroke="var(--color-line-strong)"
      stroke-width="2"
      stroke-dasharray={details.terrain === null ? "6 6" : undefined}
    />
  </svg>
  {#if sprite}
    <EntityPortrait
      {sprite}
      tint={details.owner?.color ?? tint}
      width={width * 1.08}
      height={width * 1.155 * 1.08}
      ghost={rising}
      disabled={details.building !== null && isDisabled(details.building)}
      class="absolute -top-[4%] -left-[4%]"
    />
  {/if}
</div>
