<script lang="ts">
  import { scaleLinear } from "d3-scale";
  import { line } from "d3-shape";

  import type { ChartPoint } from "./frame";

  type SparklineProps = {
    points: readonly ChartPoint[];
    /** From where to where each axis goes, in its own units. */
    x: readonly [number, number];
    y: readonly [number, number];
    /** What the line is to be read against. */
    reference?: number;
    /** Any CSS color: the one of what the line is about. */
    color?: string;
    muted?: boolean;
    compact?: boolean;
    width?: number;
    height?: number;
  };
  const {
    points,
    x,
    y,
    reference,
    color,
    muted = false,
    compact = false,
    width = compact ? 65 : 120,
    height = compact ? 23 : 32,
  }: SparklineProps = $props();

  /** Room for the dot the line ends with. */
  const ink = $derived(color ?? (muted ? "var(--color-fg-subtle)" : "var(--color-accent)"));
  const PAD = 4;
  const scaleX = $derived(scaleLinear(x, [0, width - PAD]));
  const scaleY = $derived(scaleLinear(y, [height - PAD, PAD]));
  const path = $derived(
    line<ChartPoint>(
      (point) => scaleX(point.x),
      (point) => scaleY(point.y),
    )(points),
  );
  const end = $derived(points.at(-1));
</script>

<!-- How something went at a glance, beside the figure it comes to: that is what is read out. -->
<svg {width} {height} aria-hidden="true" class="block shrink-0">
  {#if reference !== undefined}
    <path d="M0 {scaleY(reference)}H{width}" fill="none" stroke="var(--color-line-strong)" stroke-dasharray="3 4" />
  {/if}
  <path d={path} fill="none" stroke={ink} stroke-width="1.75" stroke-linejoin="round" />
  {#if end}
    <circle cx={scaleX(end.x)} cy={scaleY(end.y)} r="2.5" fill={ink} />
  {/if}
</svg>
