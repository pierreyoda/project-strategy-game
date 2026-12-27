<script lang="ts">
  import type { Snippet } from "svelte";

  import { type ChartPoint, chartFrame, nearestPoint } from "./frame";

  type ChartReadoutProps = {
    /** Those the pointer reads: it goes to the nearest one along the horizontal axis. */
    points: readonly ChartPoint[];
    /** What is said of a point. */
    children: Snippet<[ChartPoint]>;
  };
  const { points, children }: ChartReadoutProps = $props();

  const frame = chartFrame();
  const point = $derived(frame.at === null ? null : nearestPoint(points, frame.at));
  const left = $derived(point ? frame.x(point.x) : 0);
  /** On the side of the point there is more room on. */
  const before = $derived(left > frame.width / 2);
</script>

{#if point}
  <div class="pointer-events-none absolute inset-y-0" style:left="{left}px">
    <i class="absolute w-px bg-line-strong" style:top="{frame.pad.top}px" style:bottom="{frame.pad.bottom}px"></i>
    <i class="absolute size-2 -translate-1/2 rounded-full bg-fg ring-2 ring-surface" style:top="{frame.y(point.y)}px"
    ></i>
    <div
      class={[
        "absolute top-0 rounded-tl-cut-sm rounded-br-cut-sm border border-line-strong bg-surface-overlay px-2 py-1 chamfer",
        "text-xs whitespace-nowrap text-fg-muted tabular-nums",
        before ? "right-2" : "left-2",
      ]}
    >
      {@render children(point)}
    </div>
  </div>
{/if}
