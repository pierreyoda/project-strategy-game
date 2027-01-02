<script lang="ts" module>
  import Button from "../../../shared/ui/Button.svelte";
  import { formatQuantity } from "../resources";
  import type { ReplacementView } from "../state/combat";
  import type { Dilution } from "../state/experience";
  import { type Shortfall, amountText, shortfallText } from "../state/stocks";
  import OrderTooltip from "./building/OrderTooltip.svelte";
  import { dilutionText } from "./experienceText";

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
    /** What it takes away from what the unit has learned, `null` in a scenario without experience. */
    dilution?: Dilution | null;
    /** Why no order can be given, as the button's tooltip; `null` lets it be. */
    unavailable?: string | null;
    onReplace: () => void;
  };
  const { replacement, dilution = null, unavailable = null, onReplace }: ReplaceCompanyProps = $props();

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
<div class="offer pt-[9px] text-xs">
  <OrderTooltip
    unavailable={unavailable ?? refusal}
    lacking={offer?.lacking}
    cost={offer?.cost}
    class="w-full shrink-0"
  >
    {#snippet children(greyed)}
      <Button size="sm" class="replace w-full" disabled={greyed} onclick={onReplace}>Replace a company</Button>
    {/snippet}
  </OrderTooltip>
  <div>
    {#if offer}
      <p class="m-0 text-fg-muted">
        {#each asked as { text, lacking }, index (text)}{index > 0 ? ", " : ""}<span class={{ "text-danger": lacking }}>
            {text}
          </span>{/each}
      </p>
      {#if dilution && dilution.points > 0}
        <p class={["m-0", dilution.tier ? "text-warning" : "text-fg-muted"]}>
          {dilutionText(dilution)}
        </p>
      {/if}
      {#each offer.lacking as shortfall (shortfall.resource)}
        <p class="m-0 text-danger">Missing {shortfallText(shortfall).replace(" more ", " ")}: {comesText(shortfall)}</p>
      {/each}
    {:else}
      <p class="m-0 text-fg-subtle">{refusal}</p>
    {/if}
  </div>
</div>

<style>
  .offer {
    display: flex;
    align-items: center;
    gap: 12px;
    line-height: 1.35;
  }
  .offer :global(.replace) {
    background: var(--color-accent);
    color: var(--color-ivory);
  }
  @container (width >= 440px) {
    .offer > :global(span) {
      width: 158px;
    }
  }
  @container (width < 440px) {
    .offer {
      flex-direction: column;
      align-items: stretch;
      gap: 6px;
    }
  }
</style>
