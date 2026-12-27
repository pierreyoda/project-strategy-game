<script lang="ts">
  import { chartFrame } from "./frame";

  type ChartAxisXProps = {
    /** What to say where; without any, round figures. */
    ticks?: readonly { x: number; text: string }[];
  };
  const { ticks }: ChartAxisXProps = $props();

  const frame = chartFrame();
  const shown = $derived(ticks ?? frame.x.ticks(6).map((x) => ({ x, text: frame.x.tickFormat(6)(x) })));

  /** Those at either end stay within the plot. */
  const anchorAt = (x: number) => {
    const [first, last] = frame.x.domain();
    return x <= first ? "start" : x >= last ? "end" : "middle";
  };
</script>

{#each shown as { x, text } (x)}
  <text x={frame.x(x)} y={frame.height - 2} text-anchor={anchorAt(x)} class="fill-fg-subtle text-xs tabular-nums">
    {text}
  </text>
{/each}
