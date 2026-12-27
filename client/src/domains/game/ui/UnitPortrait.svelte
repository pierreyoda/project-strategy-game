<script lang="ts">
  import EntityPortrait from "../../map/components/EntityPortrait.svelte";
  import { UNIT_SPRITES, USE_NATO_COUNTERS, isUnitType } from "../../map/entities";

  type UnitPortraitProps = {
    /** Its template's type, `null` for one the simulation could not name: nothing is drawn of it. */
    type: string | null;
    tint: number;
    /** Faded, for one that is not there yet. */
    ghost?: boolean;
  };
  const { type, tint, ghost = false }: UnitPortraitProps = $props();
</script>

<!-- A division's counter, as the map draws it. -->
<div class="relative h-11 w-16 shrink-0">
  {#if type !== null && isUnitType(type)}
    <EntityPortrait
      sprite={UNIT_SPRITES[type]}
      {tint}
      {ghost}
      width={USE_NATO_COUNTERS ? 86 : 64}
      height={USE_NATO_COUNTERS ? 99 : 74}
      class="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-[46%]"
    />
  {/if}
</div>
