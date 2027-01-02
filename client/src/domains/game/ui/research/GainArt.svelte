<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import type { Gain } from "./technologyText";

  type GainArtProps = {
    gain: Pick<Gain, "sprite" | "kind" | "icon">;
    tint: number;
    /** Side on the page, in CSS pixels. */
    size: number;
  };
  const { gain, tint, size }: GainArtProps = $props();

  // past the frame, as a building overhangs its tile on the map
  const width = $derived(size * (gain.kind === "division" ? 1.25 : 1.2));
</script>

<!-- What a technology brings, in a picture: under the sky for what the map shows, or else its icon. -->
<span class="art" style:width="{size}px" style:height="{size}px">
  {#if gain.sprite}
    <EntityPortrait
      sprite={gain.sprite}
      {tint}
      {width}
      height={width * 1.155}
      class={gain.kind === "division" ? "absolute" : "absolute -translate-y-[6%]"}
    />
  {:else}
    <Icon glyph name={gain.icon} size={size > 44 ? "xl" : "lg"} />
  {/if}
</span>

<style>
  .art {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
    overflow: hidden;
    border: 1px solid #0f3b4c55;
    border-radius: 7px 0;
    corner-shape: bevel;
    background: linear-gradient(#a9d2cf, #d9e2bf);
    color: #0f4a5b;
  }
</style>
