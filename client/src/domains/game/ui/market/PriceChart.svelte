<script lang="ts">
  import Chart from "../../../../shared/ui/chart/Chart.svelte";
  import ChartAxisX from "../../../../shared/ui/chart/ChartAxisX.svelte";
  import ChartAxisY from "../../../../shared/ui/chart/ChartAxisY.svelte";
  import ChartLine from "../../../../shared/ui/chart/ChartLine.svelte";
  import ChartReadout from "../../../../shared/ui/chart/ChartReadout.svelte";
  import ChartReference from "../../../../shared/ui/chart/ChartReference.svelte";
  import { extentOf } from "../../../../shared/ui/chart/frame";
  import { RESOURCE_NAMES, formatQuantity } from "../../resources";
  import type { GoodMeta } from "../../session/protocol";
  import { USUAL_RATE } from "../../state/market";
  import { AROUND_USUAL, TURNS_SHOWN, priceText, priceTicks, ratesOf, whenText } from "./marketText";

  type PriceChartProps = {
    good: GoodMeta;
    /** Where the deal being made up would leave its price, `null` when it is not in it. */
    after: number | null;
  };
  const { good, after }: PriceChartProps = $props();

  const [FIRST, NOW] = TURNS_SHOWN;
  /** Where the price after the deal is, always kept clear for the line not to shift once there is one. */
  const AFTER = 3;

  const name = $derived(RESOURCE_NAMES[good.resource]);
  const about = $derived(priceText(good, after));
  const priceOf = (rate: number) => (good.buy * rate) / USUAL_RATE;
  const prices = $derived(ratesOf(good).map(({ x, y }) => ({ x, y: priceOf(y) })));
  const next = $derived(after === null ? [] : [prices[prices.length - 1], { x: AFTER, y: priceOf(after) }]);
  const shown = $derived([...prices, ...next].map(({ y }) => y));
  const range = $derived(extentOf(shown, [priceOf(AROUND_USUAL[0]), priceOf(AROUND_USUAL[1])]));
</script>

<!-- What a good cost over the last turns, against what it usually does, and what this deal would make of it. -->
<div>
  <Chart
    label="{name}. {about}"
    x={[FIRST, AFTER]}
    y={range}
    height={132}
    pad={{ top: 12, right: 4, bottom: 24, left: 44 }}
    class="mt-2"
  >
    {#snippet heading()}
      <div class="flex flex-wrap items-baseline gap-x-3">
        <h3 class="m-0 font-display text-sm font-semibold tracking-wider uppercase">{name}</h3>
        <p class="m-0 text-xs text-fg-subtle tabular-nums">{about}</p>
      </div>
    {/snippet}
    <ChartReference y={good.buy} />
    <ChartAxisY grid ticks={priceTicks(shown, good.buy, range)} />
    <ChartAxisX
      ticks={[
        { x: FIRST, text: whenText(FIRST) },
        { x: NOW, text: "now" },
        ...(after === null ? [] : [{ x: AFTER, text: "after" }]),
      ]}
    />
    {#if after !== null}
      <ChartLine points={next} color="var(--color-warning)" dashed ended />
    {/if}
    <ChartLine points={prices} color="var(--color-signal)" ended />
    {#snippet over()}
      <ChartReadout points={[...prices, ...next.slice(1)]}>
        {#snippet children({ x, y })}
          {whenText(x)} · <span class="font-semibold text-fg">{formatQuantity(Math.round(y))}</span>
        {/snippet}
      </ChartReadout>
    {/snippet}
  </Chart>
</div>
