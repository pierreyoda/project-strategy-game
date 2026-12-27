<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import Sparkline from "../../../../shared/ui/chart/Sparkline.svelte";
  import { extentOf } from "../../../../shared/ui/chart/frame";
  import { RESOURCE_NAMES, type ResourceStock, type StoredResource, formatQuantity } from "../../resources";
  import type { Deal, MarketMeta } from "../../session/protocol";
  import { USUAL_RATE, priceAt } from "../../state/market";
  import DealAmount from "./DealAmount.svelte";
  import { AROUND_USUAL, TURNS_SHOWN, changeText, ratesOf } from "./marketText";

  type MarketGoodsProps = {
    market: MarketMeta;
    stocks: Record<StoredResource, ResourceStock>;
    deal: Deal;
    /** The good looked into, whose chart is shown. */
    picked: StoredResource;
    onPick: (resource: StoredResource) => void;
    onLots: (resource: StoredResource, lots: number) => void;
  };
  const { market, stocks, deal, picked, onPick, onLots }: MarketGoodsProps = $props();
</script>

{#snippet price(credits: number, lot: number, rate?: number)}
  <div class="flex flex-col">
    <span class="price">
      <Icon name="credits" size="xs" class="text-resource-credits" />
      {formatQuantity(credits)}
      {#if rate !== undefined && changeText(rate)}
        <span class={["text-xs", rate > USUAL_RATE ? "text-warning" : "text-accent"]}>{changeText(rate)}</span>
      {/if}
    </span>
    <span class="pl-4.5 text-xs text-fg-subtle tabular-nums">for {formatQuantity(lot)}</span>
  </div>
{/snippet}

<!-- What the market trades: what is held of it, how its price went, and how much of it is in the deal. -->
<table>
  <thead>
    <tr>
      <th scope="col">You hold</th>
      <th scope="col" class="past">Last {1 - TURNS_SHOWN[0]} turns</th>
      <th scope="col">Buy</th>
      <th scope="col">Sell</th>
      <th scope="col">In this deal</th>
    </tr>
  </thead>
  <tbody>
    {#each market.goods as good (good.resource)}
      {@const { resource, lot, rate } = good}
      {@const { quantity, limit } = stocks[resource]}
      {@const rates = ratesOf(good)}
      <tr class:picked={resource === picked}>
        <th scope="row">
          <button type="button" aria-pressed={resource === picked} onclick={() => onPick(resource)}>
            <Icon name={resource} size="lg" style="color: var(--color-resource-{resource})" />
            <span class="flex min-w-0 flex-col items-start">
              <span class="font-semibold">{RESOURCE_NAMES[resource]}</span>
              <span class="text-xs text-fg-subtle tabular-nums">
                {formatQuantity(quantity)}{limit === null ? "" : ` of ${formatQuantity(limit)}`} held
              </span>
            </span>
          </button>
        </th>
        <td class="past">
          <Sparkline
            points={rates}
            x={TURNS_SHOWN}
            y={extentOf(
              rates.map(({ y }) => y),
              AROUND_USUAL,
            )}
            reference={USUAL_RATE}
            color="var(--color-resource-{resource})"
          />
        </td>
        <td>{@render price(priceAt(good.buy, rate), lot, rate)}</td>
        <td>{@render price(priceAt(good.sell, rate), lot)}</td>
        <td class="amount">
          <DealAmount
            {good}
            held={quantity}
            lots={deal[resource] ?? 0}
            onLots={(lots) => {
              onPick(resource);
              onLots(resource, lots);
            }}
          />
        </td>
      </tr>
    {/each}
  </tbody>
</table>

<style lang="postcss">
  @reference "../../../../index.css";

  table {
    @apply w-full border-separate border-spacing-0 text-sm;
  }
  th,
  td {
    @apply border-b border-line px-2 text-left font-normal first:pl-5 last:pr-5;
  }
  thead th {
    @apply h-9 font-display text-xs font-semibold tracking-widest whitespace-nowrap text-fg-subtle uppercase;
  }
  tbody tr {
    @apply relative h-14.5 transition-colors duration-150 hover:bg-surface-raised/50;
    &.picked {
      @apply bg-surface-raised;
    }
  }
  /* the whole line picks the good, but for the amount */
  button {
    @apply flex w-full cursor-pointer items-center gap-3 text-left outline-none;
    &::after {
      @apply absolute inset-0 content-[""];
    }
    &:focus-visible::after {
      @apply outline-2 -outline-offset-2 outline-accent;
    }
  }
  .amount {
    @apply relative z-1 w-0;
  }
  .price {
    @apply flex items-center gap-1.5 font-display text-[17px]/5 font-semibold tabular-nums;
  }
  /* on a narrow desk, the chart under the table has them */
  @container desk (width < 42rem) {
    .past {
      @apply hidden;
    }
  }
</style>
