<script lang="ts" module>
  import Button from "../../../shared/ui/Button.svelte";
  import { formatQuantity } from "../resources";
  import type { ReplacementView } from "../state/combat";
  import { type Shortfall, amountText, shortfallText } from "../state/stocks";
  import OrderTooltip from "./building/OrderTooltip.svelte";

  const comesText = ({ turns, noRoom }: Shortfall): string =>
    noRoom
      ? "there is no room for it"
      : turns === null
        ? "none coming in"
        : `there in ${turns} ${turns === 1 ? "turn" : "turns"}`;
</script>

<script lang="ts">
  import { RESOURCES } from "../resources";

  type ReplaceCompanyProps = {
    replacement: ReplacementView;
    /** Why no order can be given, as the button's tooltip; `null` lets it be. */
    unavailable?: string | null;
    onReplace: () => void;
  };
  const { replacement, unavailable = null, onReplace }: ReplaceCompanyProps = $props();

  const offer = $derived(replacement.refusal === null ? replacement : null);
  const refusal = $derived(
    replacement.refusal === null
      ? null
      : `${replacement.refusal.charAt(0).toUpperCase()}${replacement.refusal.slice(1)}`,
  );
  const lacks = (resource: string) => offer?.lacking.some((shortfall) => shortfall.resource === resource);
  /** What it takes, one by one, what is missing marked. */
  const asked = $derived(
    offer
      ? [
          ...RESOURCES.flatMap((resource) => {
            const amount = offer.cost[resource] ?? 0;
            return amount > 0 ? [{ text: amountText(resource, amount), lacking: lacks(resource) }] : [];
          }),
          { text: `${formatQuantity(offer.people)} people`, lacking: false },
        ]
      : [],
  );
</script>

<!-- Having one of a division's lost companies replaced: what it takes, or what is in the way. -->
<div class="mt-2.5 border-t border-line pt-2.5 text-xs">
  <OrderTooltip unavailable={unavailable ?? refusal} lacking={offer?.lacking} cost={offer?.cost} class="w-full">
    {#snippet children(greyed)}
      <Button size="sm" class="w-full" disabled={greyed} onclick={onReplace}>Replace a company</Button>
    {/snippet}
  </OrderTooltip>
  {#if offer}
    <p class="m-0 mt-1.5 text-fg-muted">
      {#each asked as { text, lacking }, index (text)}{index > 0 ? ", " : ""}<span class={{ "text-danger": lacking }}>
          {text}
        </span>{/each}
    </p>
    {#each offer.lacking as shortfall (shortfall.resource)}
      <p class="m-0 text-danger">Missing {shortfallText(shortfall).replace(" more ", " ")}: {comesText(shortfall)}</p>
    {/each}
  {:else}
    <p class="m-0 mt-1.5 text-fg-subtle">{refusal}</p>
  {/if}
</div>
