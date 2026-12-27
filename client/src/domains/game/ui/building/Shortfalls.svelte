<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { formatQuantity } from "../../resources";
  import type { Deal, ResourceAmounts } from "../../session/protocol";
  import { marketOfferFor } from "../../state/market";
  import { type Shortfall, shortfallText, turnsToPay } from "../../state/stocks";
  import { marketAccess } from "../market/access";
  import { offerNote, offerText } from "../market/marketText";

  type ShortfallsProps = {
    /** What the nation's stocks lack to pay for something: at least one thing. */
    lacking: readonly Shortfall[];
    /** What it costs, all of it: what the market sells for it has to leave enough for the rest. */
    cost: ResourceAmounts;
    /** Called once the market made up what is missing. */
    onPaidFor?: () => void;
  };
  const { lacking, cost, onPaidFor }: ShortfallsProps = $props();

  const access = marketAccess();
  const offer = $derived(access ? marketOfferFor(access.market, cost, access.stocks) : null);
  const take = async (deal: Deal) => {
    await access?.trade(deal);
    onPaidFor?.();
  };

  const all = $derived(turnsToPay(lacking));
  const counted = (turns: number) => `${turns} ${turns === 1 ? "turn" : "turns"}`;
  const whenOf = ({ turns, noRoom }: Shortfall) =>
    noRoom ? "no room for it" : turns === null ? "none coming in" : `in ${counted(turns)}`;
</script>

<!--
  What is missing to pay for an order, and when it will be there: what a greyed button says when pointed at. The
  market may make up for it at once, the order staying the player's to give.
-->
<div class="flex flex-col gap-1.5 tabular-nums">
  <span class="font-display text-2xs font-semibold tracking-widest text-fg-subtle uppercase">Not enough yet</span>
  <ul class="m-0 flex list-none flex-col gap-1 p-0">
    {#each lacking as shortfall (shortfall.resource)}
      <li class="flex items-center gap-2 whitespace-nowrap">
        <Icon name={shortfall.resource} size="sm" style="color: var(--color-resource-{shortfall.resource})" />
        <span class="text-fg">{shortfallText(shortfall)}</span>
        <span class={["ml-auto pl-4", shortfall.turns === null ? "text-danger" : "text-fg"]}>{whenOf(shortfall)}</span>
      </li>
    {/each}
  </ul>
  <span class="text-xs text-fg-subtle">
    {#if all === null}
      Never enough, at this turn's income.
    {:else if lacking.length > 1}
      All of it in {counted(all)}, at this turn's income.
    {:else}
      At this turn's income.
    {/if}
  </span>
  {#if access && offer}
    <div class="mt-1 flex flex-col gap-1.5 border-t border-line pt-2.5">
      <Button variant="primary" size="sm" class="w-full" disabled={!offer.ready} onclick={() => void take(offer.deal)}>
        <span class="inline-flex items-center gap-1.5">
          {offerText(offer)} · <Icon name="credits" size="xs" label="credits" />
          {formatQuantity(Math.abs(offer.cost))}
        </span>
      </Button>
      <span class="text-xs text-fg-subtle">{offerNote(offer, access.stocks.credits.quantity)}</span>
    </div>
  {/if}
</div>
