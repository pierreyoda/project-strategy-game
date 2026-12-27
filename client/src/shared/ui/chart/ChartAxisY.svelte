<script lang="ts">
  import { chartFrame } from "./frame";

  type ChartAxisYProps = {
    /** What to say where; without any, round figures. */
    ticks?: readonly { y: number; text: string }[];
    /** Whether a line goes across the plot from each. */
    grid?: boolean;
  };
  const { ticks, grid = false }: ChartAxisYProps = $props();

  const frame = chartFrame();
  const shown = $derived(ticks ?? frame.y.ticks(4).map((y) => ({ y, text: frame.y.tickFormat(4)(y) })));
</script>

{#each shown as { y, text } (y)}
  {#if grid}
    <path d="M{frame.pad.left} {frame.y(y)}H{frame.width - frame.pad.right}" stroke="var(--color-line)" />
  {/if}
  <text x="0" y={frame.y(y)} dy="0.32em" class="fill-fg-subtle text-xs tabular-nums">{text}</text>
{/each}
