<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import Chart from "./Chart.svelte";
  import ChartAxisX from "./ChartAxisX.svelte";
  import ChartAxisY from "./ChartAxisY.svelte";
  import ChartLine from "./ChartLine.svelte";
  import ChartReadout from "./ChartReadout.svelte";
  import ChartReference from "./ChartReference.svelte";

  /** A price that was pushed up on turn 14, and eases back. */
  const price = Array.from({ length: 30 }, (_, turn) => ({
    x: turn + 1,
    y: turn < 13 ? 52 : Math.round(52 + 18 * 0.92 ** (turn - 13)),
  }));
  const next = [price[price.length - 1], { x: 33, y: 63 }];
  const color = "var(--color-resource-metals)";
  const pad = { top: 8, bottom: 22, left: 32 };

  const { Story } = defineMeta({ title: "UI/Chart", component: Chart, tags: ["autodocs"] });
</script>

<!-- The parts of a chart, put together: hover it to read each turn. -->
<Story name="Line, axes, reference and readout" asChild>
  <div class="max-w-3xl bg-surface p-4">
    <Chart
      label="Price of 10 metals: 52 until turn 14, then 70, and 57 now."
      x={[1, 33]}
      y={[48, 72]}
      height={160}
      {pad}
    >
      <ChartAxisY grid />
      <ChartAxisX />
      <ChartReference y={52} />
      <ChartLine points={next} color="var(--color-warning)" dashed />
      <ChartLine points={price} {color} ended />
      {#snippet over()}
        <ChartReadout points={price}>
          {#snippet children({ x, y })}Turn {x} · <span class="font-semibold text-fg">{y}</span>{/snippet}
        </ChartReadout>
      {/snippet}
    </Chart>
  </div>
</Story>

<!-- Axes that say what they are told, for what has no round figures. -->
<Story name="Its own ticks" asChild>
  <div class="max-w-md bg-surface p-4">
    <Chart label="Price of 10 metals: 57 now." x={[1, 30]} y={[48, 72]} height={112} {pad}>
      <ChartAxisY ticks={[{ y: 52, text: "52" }]} />
      <ChartAxisX
        ticks={[
          { x: 1, text: "30 turns ago" },
          { x: 30, text: "now" },
        ]}
      />
      <ChartReference y={52} />
      <ChartLine points={price} {color} ended />
    </Chart>
  </div>
</Story>

<!-- The first turn of a game: a point is all there is. -->
<Story name="A single point" asChild>
  <div class="max-w-md bg-surface p-4">
    <Chart label="Price of 10 metals: 52." x={[-29, 0]} y={[48, 56]} height={112} {pad}>
      <ChartReference y={52} />
      <ChartLine points={[{ x: 0, y: 52 }]} {color} ended />
    </Chart>
  </div>
</Story>
