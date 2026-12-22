<script lang="ts">
  import { constructionProgress } from "../../../map/constructions";

  type WorksRingProps = {
    turnsLeft: number;
    turnsTotal: number;
    /** Width on the page, in CSS pixels; the hexagon's own proportions make the height. */
    width?: number;
  };
  const { turnsLeft, turnsTotal, width = 44 }: WorksRingProps = $props();

  /** The hexagon of the map's construction overlay, pointy-top in a 100 × 115.5 box, clockwise from its top. */
  const HEX = "50,3 97,30 97,85.5 50,112.5 3,85.5 3,30";
  const progress = $derived(constructionProgress({ turnsLeft, turnsTotal }));
</script>

<!-- The turns works have left, in the ring the map draws around them. -->
<div class="relative grid shrink-0 place-items-center" style:width="{width}px" style:height="{width * 1.155}px">
  <svg class="absolute inset-0 size-full overflow-visible" viewBox="0 0 100 115.5" aria-hidden="true">
    <polygon points={HEX} class="track" />
    <polygon points={HEX} class="ring" pathLength="100" stroke-dasharray="{100 * progress} 100" />
  </svg>
  <span
    class="relative font-display font-bold text-fg tabular-nums"
    style:font-size="{width * 0.46}px"
    style:line-height="1"
    aria-label="{turnsLeft} {turnsLeft === 1 ? 'turn' : 'turns'} left"
  >
    {turnsLeft}
  </span>
</div>

<style>
  .track {
    fill: var(--color-surface-overlay);
    stroke: color-mix(in oklab, var(--color-fg) 14%, transparent);
    stroke-width: 6;
  }
  .ring {
    fill: none;
    stroke: var(--color-accent);
    stroke-width: 6;
    stroke-linecap: round;
    filter: drop-shadow(0 0 3px var(--color-accent));
  }
</style>
