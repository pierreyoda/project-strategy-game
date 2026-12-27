<script lang="ts">
  import { chartFrame } from "./frame";

  type ChartReferenceProps = {
    /** What the lines are to be read against, in the units of the vertical axis. */
    y: number;
  };
  const { y }: ChartReferenceProps = $props();

  const frame = chartFrame();
</script>

<path
  d="M{frame.pad.left} {frame.y(y)}H{frame.width - frame.pad.right}"
  fill="none"
  stroke="var(--color-line-strong)"
  stroke-dasharray="3 4"
/>
