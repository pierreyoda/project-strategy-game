<script lang="ts">
  import { line } from "d3-shape";

  import { type ChartPoint, chartFrame } from "./frame";

  type ChartLineProps = {
    points: readonly ChartPoint[];
    /** Any CSS color: the one of what the line is about, `var(--color-resource-metals)`. */
    color: string;
    /** In dashes: what is planned, rather than what was. */
    dashed?: boolean;
    /** Whether its last point is marked with a dot, for a line of a single point to show as well. */
    ended?: boolean;
  };
  const { points, color, dashed = false, ended = false }: ChartLineProps = $props();

  const frame = chartFrame();
  const path = $derived(
    line<ChartPoint>(
      ({ x }) => frame.x(x),
      ({ y }) => frame.y(y),
    )(points),
  );
  const end = $derived(ended ? points.at(-1) : undefined);
</script>

<path
  d={path}
  fill="none"
  stroke={color}
  stroke-width="2"
  stroke-linejoin="round"
  stroke-dasharray={dashed ? "4 4" : undefined}
/>
{#if end}
  <!-- a ring of the panel's own color sets it apart from the lines it stands on -->
  <circle cx={frame.x(end.x)} cy={frame.y(end.y)} r="4" fill={color} stroke="var(--color-surface)" stroke-width="2" />
{/if}
