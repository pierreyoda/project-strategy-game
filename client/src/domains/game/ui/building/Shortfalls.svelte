<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { type Shortfall, shortfallText, turnsToPay } from "../../state/stocks";

  type ShortfallsProps = {
    /** What the nation's stocks lack to pay for something: at least one thing. */
    lacking: readonly Shortfall[];
  };
  const { lacking }: ShortfallsProps = $props();

  const all = $derived(turnsToPay(lacking));
  const counted = (turns: number) => `${turns} ${turns === 1 ? "turn" : "turns"}`;
  const whenOf = ({ turns, noRoom }: Shortfall) =>
    noRoom ? "no room for it" : turns === null ? "none coming in" : `in ${counted(turns)}`;
</script>

<!-- What is missing to pay for an order, and when it will be there: what a greyed button says when pointed at. -->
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
</div>
