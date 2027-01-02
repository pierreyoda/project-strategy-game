<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import EntityPortrait from "../../map/components/EntityPortrait.svelte";
  import { buildingDrawing } from "../../map/entities";
  import { map, entities, deposits } from "./landfallMap";
  import IvoryScene from "./IvoryScene.svelte";
  import { YOU } from "./tile/tileSamples";
  import Badge from "../../../shared/ui/Badge.svelte";
  import Button from "../../../shared/ui/Button.svelte";
  import Icon from "../../../shared/ui/Icon.svelte";
  import Panel from "../../../shared/ui/Panel.svelte";
  import Tooltip from "../../../shared/ui/Tooltip.svelte";
  import Chart from "../../../shared/ui/chart/Chart.svelte";
  import ChartLine from "../../../shared/ui/chart/ChartLine.svelte";
  import ChartAxisY from "../../../shared/ui/chart/ChartAxisY.svelte";
  import ChartAxisX from "../../../shared/ui/chart/ChartAxisX.svelte";
  import ChartReadout from "../../../shared/ui/chart/ChartReadout.svelte";
  import Sparkline from "../../../shared/ui/chart/Sparkline.svelte";

  import { midGame } from "./toolbar/toolbarSamples";
  import { netIncome, RESOURCE_NAMES } from "../resources";
  const { Story } = defineMeta({ title: "UI/On the map", parameters: { layout: "fullscreen" } });

  const goods = [
    {
      key: "metals",
      building: "mine_2",
      prices: [41, 43, 43, 47, 45, 46, 51, 54, 49, 47, 50, 53, 52, 55, 57, 56, 60, 62],
    },
    {
      key: "food",
      building: "farm_2",
      prices: [32, 35, 34, 32, 28, 30, 26, 22, 24, 25, 26, 23, 22, 20, 18, 19, 21, 20],
    },
    {
      key: "oil",
      building: "oil_plant_2",
      prices: [45, 46, 43, 39, 41, 43, 47, 45, 42, 38, 39, 45, 42, 43, 44, 47, 46, 48],
    },
  ] as const;
  const series = goods.map((g) => ({
    ...g,
    points: g.prices.map((y, i) => ({ x: 20 + i, y })),
    price: g.prices[17],
    low: Math.min(...g.prices) - 3,
    high: Math.max(...g.prices) + 3,
  }));
</script>

<script lang="ts">
  let index = $state(0),
    lots = $state(1),
    confirm = $state(false),
    shown = $state(true);
  const item = $derived(series[index]);
  const cost = $derived(item.price * lots);
  const stock = $derived(midGame[item.key]);
  let samples = $state(false);
</script>

<Story name="Landfall market" asChild>
  <IvoryScene>
    {#snippet terrain()}
      <div class="absolute -top-[704px] -left-[1158px]">
        <MapStoryStage {map} zoom={2.2}>
          {#snippet children(pixi, layout)}
            <DepositRenderer {pixi} {map} {layout} {deposits} />
            <MapEntityRenderer {pixi} {map} {layout} {entities} />
            <MapParticleRenderer {pixi} {map} {layout} {entities} {deposits} />
          {/snippet}
        </MapStoryStage>
      </div>
    {/snippet}
    {#snippet study()}
      <div class="study">
        <button class="toggle" aria-expanded={samples} onclick={() => (samples = !samples)}>
          {samples ? "Hide" : "Show"} component samples <Icon name="chevron-down" size="xs" />
        </button>
        {#if samples}
          <div class="samples ivory">
            <div>
              <Button class="min-w-[94px]" size="sm" variant="primary" icon="check" onclick={() => (samples = false)}>
                Apply
              </Button>
              <Button size="sm" onclick={() => (samples = false)}>Cancel</Button>
              <Button
                size="sm"
                variant="danger"
                onclick={() => {
                  lots = 1;
                  confirm = false;
                }}
              >
                Reset
              </Button>
              <Button size="sm" disabled icon="plus" aria-label="Unavailable" />
            </div>
            <div>
              <Badge tone="success" icon="check">Ready</Badge><Badge tone="warning" icon="warning">Low</Badge><Badge
                tone="danger"
              >
                Offline
              </Badge><Badge>Idle</Badge>
            </div>
            <div>
              {#each ["metals", "food", "oil", "water", "electricity", "credits"] as const as resource (resource)}
                <Tooltip title={resource} content="Resource icon" delay={100}>
                  <Icon name={resource} glyph framed size="lg" />
                </Tooltip>
              {/each}
            </div>
          </div>
        {/if}
        {#if !shown}<Button variant="primary" onclick={() => (shown = true)}>Open market</Button>{/if}
        {#if shown}
          <Panel variant="ivory" padding="none" title="Market" eyebrow="Landfall · Turn 37">
            {#snippet illustration()}<EntityPortrait
                sprite={buildingDrawing(item.building, 2)!.sprite}
                tint={YOU.color}
                width={94}
                height={108}
              />{/snippet}
            {#snippet actions()}<Button
                variant="close"
                aria-label="Close market"
                icon="close"
                onclick={() => (shown = false)}
              />{/snippet}
            <div class="body">
              <div class="quotes">
                {#each series as g, i (g.key)}
                  <button
                    class="row"
                    aria-pressed={index === i}
                    onclick={() => {
                      index = i;
                      lots = 1;
                      confirm = false;
                    }}
                  >
                    <Icon glyph framed name={g.key} size="xl" /><b>{RESOURCE_NAMES[g.key]}</b>
                    <Sparkline points={g.points} x={[20, 37]} y={[g.low, g.high]} muted={index !== i} compact />
                    <span class="price">{g.price}<Icon name="credits" size="sm" /></span>
                    <Badge tone={netIncome(midGame[g.key]) < 0 ? "danger" : "success"}>
                      {netIncome(midGame[g.key]) > 0 ? "+" : ""}{netIncome(midGame[g.key])}
                    </Badge>
                  </button>
                {/each}
              </div>
              <div class="graph">
                <Chart
                  label={RESOURCE_NAMES[item.key] + " price history"}
                  x={[20, 37]}
                  y={[item.low, item.high]}
                  height={91}
                  pad={{ top: 6, bottom: 22, left: 27, right: 12 }}
                >
                  {#snippet heading()}
                    <div class="line">
                      <strong>{RESOURCE_NAMES[item.key]} · 10 units</strong>
                      <Tooltip
                        title="Market price"
                        content="Credits for a lot of 10 units. The signed badge shows your net production per turn."
                        delay={100}
                      >
                        <Button size="sm" icon="info" variant="ghost" aria-label="Explain prices" />
                      </Tooltip>
                      <small class="ml-auto">In stock · {stock.quantity}</small>
                    </div>
                  {/snippet}<ChartAxisY grid /><ChartAxisX /><ChartLine points={item.points} color="#ffcb76" ended />
                  {#snippet over()}<ChartReadout points={item.points}>
                      {#snippet children({ x, y })}Turn {x} · {y} credits{/snippet}
                    </ChartReadout>{/snippet}
                </Chart>
              </div>

              {#if confirm}<p role="status">
                  Preview · {stock.quantity + lots * 10}
                  {item.key} in stock · {midGame.credits.quantity - cost} credits left
                </p>{/if}
            </div>
            {#snippet footer()}<Button
                size="sm"
                icon="minus"
                aria-label="Remove lot"
                disabled={lots === 1}
                onclick={() => {
                  lots--;
                  confirm = false;
                }}
              />
              <b class="quantity">{lots * 10}</b>
              <Button
                size="sm"
                icon="plus"
                aria-label="Add lot"
                disabled={cost + item.price > midGame.credits.quantity}
                onclick={() => {
                  lots++;
                  confirm = false;
                }}
              />
              <Tooltip
                class="ml-auto"
                title="Buy order"
                content={`Receive ${lots * 10} ${item.key} for ${cost} credits. Preview only.`}
              >
                <Button
                  class="buy"
                  variant="primary"
                  icon={confirm ? "check" : "credits"}
                  onclick={() => (confirm = !confirm)}
                >
                  {confirm ? "Previewed" : "Buy · " + cost}
                </Button>
              </Tooltip>
            {/snippet}
          </Panel>
        {/if}
      </div>
    {/snippet}
  </IvoryScene>
</Story>

<style>
  .study {
    position: fixed;
    top: calc(var(--spacing-toolbar) + 16px);
    right: 16px;
    width: min(350px, calc(100vw - 32px));
    font: 600 16px/1.15 var(--font-display);
    font-variant-numeric: tabular-nums;
    max-height: calc(100dvh - var(--spacing-toolbar) - 32px);
    overflow: auto;
    scrollbar-width: thin;
    filter: drop-shadow(0 5px 10px #06182855);
  }
  .line,
  .row,
  .price {
    display: flex;
    align-items: center;
  }
  button {
    cursor: pointer;
  }
  small,
  strong,
  .row b {
    text-transform: uppercase;
    letter-spacing: 0.055em;
    font-weight: 700;
  }
  small {
    font-size: 12px;
    color: var(--color-fg-subtle);
  }
  .row {
    width: 100%;
    padding: 3px 8px;
    gap: 6px;
    border: 1px solid #c8bfa9;
    border-radius: 7px 0;
    corner-shape: bevel;
    background: #fffaf0;
  }
  .quotes {
    display: grid;
    gap: 3px;
    padding: 5px;
  }
  .row b {
    flex: 1;
    text-align: left;
  }
  .row:hover {
    border-color: #277a80;
  }
  .row[aria-pressed="true"] {
    background: linear-gradient(100deg, #ffe09e, #fff1ce);
    border-color: #bd812f;
    box-shadow: inset 4px 0 #d78a27;
  }
  .price {
    gap: 4px;
    justify-content: end;
    width: 45px;
    font-size: 18px;
    font-weight: 700;
  }
  .quantity {
    min-width: 36px;
    text-align: center;
    font-size: 20px;
  }
  .study :global(button.buy) {
    height: 34px;
    min-width: 116px;
  }
  .graph {
    margin: 0 7px 7px;
    overflow: hidden;
    border-radius: 10px 0;
    corner-shape: bevel;
  }
  p {
    padding: 8px 14px;
    color: var(--color-success);
  }

  .body {
    display: flex;
    flex-direction: column;
  }
  .graph strong {
    font-size: 14px;
  }
  .graph small {
    color: #bbd7df;
  }
  .toggle,
  .samples > div {
    display: flex;
    align-items: center;
  }
  .toggle {
    color: #fff3d6;
    font: 700 12px var(--font-display);
  }
  .toggle:hover {
    background: #31566b;
  }
  .toggle {
    margin: 3px 0 7px auto;
    gap: 5px;
    font-size: 12px;
    padding: 4px 9px;
    background: #102d40;
    border-radius: 6px 0;
    corner-shape: bevel;
  }
  .samples {
    background: linear-gradient(112deg, #fff9eb, #f5e8ca);
    color: #123047;
    padding: 9px;
    display: grid;
    gap: 9px;
    margin-bottom: 8px;
    border-radius: 10px 0;
    corner-shape: bevel;
  }
  .samples > div {
    justify-content: space-between;
    gap: 3px;
  }
  @media (min-width: 1080px) and (max-height: 780px) {
    .study {
      max-height: calc(100dvh - 200px);
    }
  }
  @media (width<1080px) {
    .study {
      width: 320px;
    }
  }
  @media (width<600px) {
    .study {
      top: 126px;
      position: absolute;
      right: 8px;
      max-width: calc(100% - 16px);
    }
  }
</style>
