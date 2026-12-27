<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import type { EntitySprite } from "../../../map/entities";

  type BuildingThumbProps = {
    /** What stands there, `null` for a slot with nothing in it. */
    sprite: EntitySprite | null;
    /** Shown in place of a sprite. */
    icon?: IconName;
    tint: number;
    /** Side on the page, in CSS pixels. */
    size?: number;
    /** Faded, for what is not there yet. */
    ghost?: boolean;
    /** Greyed, for what stands without working. */
    disabled?: boolean;
    /** The art's width over the frame's: past 1 it overflows, as a building overhangs its tile on the map. */
    zoom?: number;
  };
  const {
    sprite,
    icon = "plus",
    tint,
    size = 44,
    ghost = false,
    disabled = false,
    zoom = 1.23,
  }: BuildingThumbProps = $props();

  const art = $derived({ width: size * zoom, height: size * zoom * 1.155 });
</script>

<div
  class={[
    "relative grid shrink-0 place-items-center overflow-hidden rounded-tl-cut-md rounded-br-cut-md border chamfer",
    sprite ? "border-line-strong bg-surface-raised" : "border-dashed border-accent/70 bg-surface-sunken text-accent",
  ]}
  style:width="{size}px"
  style:height="{size}px"
>
  {#if sprite}
    <EntityPortrait
      {sprite}
      {tint}
      {...art}
      {ghost}
      {disabled}
      class="absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-[54%]"
    />
  {:else}
    <Icon name={icon} size="lg" />
  {/if}
</div>
