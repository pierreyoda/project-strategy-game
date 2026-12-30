<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { formatChange, formatQuantity } from "../../resources";
  import type { DealSummary } from "../../state/market";
  import { lineText, shortText } from "./marketText";

  type DealPanelProps = {
    summary: DealSummary;
    /** Why no deal can be made, whatever is in it; `null` lets it be. */
    unavailable?: string | null;
    onDeal: () => void;
  };
  const { summary, unavailable = null, onDeal }: DealPanelProps = $props();

  const id = $props.id();
  const { lines, cost, left } = $derived(summary);
  const refusal = $derived(unavailable ?? (left < 0 ? shortText(-left) : null));
</script>

{#snippet credits(text: string, size: "sm" | "md" = "sm")}
  {text}<Icon name="credits" {size} class="text-resource-credits" />
{/snippet}

<!-- The deal being made up, as one: all of it is made, or none. -->
<section aria-labelledby="{id}-title">
  <h3 id="{id}-title" class="m-0 font-display text-base font-semibold tracking-[.08em] text-signal uppercase">
    Your deal
  </h3>
  {#if lines.length === 0}
    <p class="m-0 mt-3 text-fg-muted">Set what to buy or sell with − and +. Several goods can go in one deal.</p>
  {:else}
    <ul class="m-0 mt-1.5 flex list-none flex-col gap-1 p-0">
      {#each lines as line (line.resource)}
        <li class="line border-b border-white/10 py-0.5">
          <span>{lineText(line)}</span>
          <b class={line.cost > 0 ? "text-danger" : "text-success"}>{@render credits(formatChange(-line.cost))}</b>
        </li>
      {/each}
    </ul>
  {/if}

  <div class="mt-auto pt-2">
    <div class="line total">
      <span>{cost < 0 ? "You get" : "You pay"}</span>
      <b>{@render credits(formatQuantity(Math.abs(cost)), "md")}</b>
    </div>
    <div class="line">
      <span class="text-fg-muted">Credits after</span>
      <b class={{ "text-danger": left < 0 }}>{left < 0 ? formatChange(left) : formatQuantity(left)}</b>
    </div>
    <Button
      variant="primary"
      size="lg"
      class="mt-[7px] !h-[38px] w-full"
      disabled={lines.length === 0 || refusal !== null}
      onclick={onDeal}
    >
      Make the deal
    </Button>
    <p class="m-0 mt-2 text-xs text-fg-subtle empty:mt-0" aria-live="polite">{refusal ?? ""}</p>
  </div>
</section>

<style lang="postcss">
  @reference "../../../../index.css";

  section {
    @apply flex flex-col text-sm;
  }
  .line {
    @apply flex items-center justify-between gap-3;
    b {
      @apply inline-flex items-center gap-1.5 font-display text-[17px]/5.5 font-semibold tabular-nums;
    }
  }
  .total {
    @apply mb-1 border-t border-line-strong pt-[5px] text-base;
    b {
      @apply text-[26px]/7.5;
    }
  }
</style>
