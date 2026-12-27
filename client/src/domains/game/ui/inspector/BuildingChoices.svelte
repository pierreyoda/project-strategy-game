<script lang="ts">
  import Badge from "../../../../shared/ui/Badge.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import Amounts from "../building/Amounts.svelte";
  import BuildingThumb from "../building/BuildingThumb.svelte";
  import { type Choice, choiceKey } from "../building/choices";
  import GridEffectText from "../building/GridEffectText.svelte";
  import { doesText } from "../building/outpostText";
  import PeopleCount from "../building/PeopleCount.svelte";
  import { type PreviewSupply, previewsSupply } from "../building/supplyPreview";

  type BuildingChoicesProps = {
    choices: readonly Choice[];
    tint: number;
    /** Why nothing can be ordered, as the choices' tooltip; `null` lets them be. */
    unavailable?: string | null;
    onChoose: (choice: Choice) => void;
    /** Show on the map how far a node pointed at would carry supply. */
    onPreview?: PreviewSupply;
  };
  const { choices, tint, unavailable = null, onChoose, onPreview }: BuildingChoicesProps = $props();
</script>

{#snippet chip(choice: Choice)}
  {@const does = doesText(choice)}
  <button
    type="button"
    class={[
      "flex max-w-66 min-w-52 flex-1 items-center gap-2 rounded-tl-cut-md rounded-br-cut-md border bg-surface-raised py-1.5 pr-3 pl-2 text-left chamfer",
      "transition-colors enabled:hover:border-accent enabled:hover:bg-surface-overlay disabled:cursor-not-allowed disabled:opacity-40",
      "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent",
      choice.favoured ? "border-accent/60" : "border-line-strong",
    ]}
    disabled={unavailable !== null}
    onclick={() => onChoose(choice)}
    {@attach previewsSupply(choice.outpost?.supply, onPreview)}
  >
    <BuildingThumb sprite={choice.sprite} {tint} size={40} />
    <span class="flex min-w-0 flex-col gap-0.5 text-xs text-fg-muted">
      <span class="flex items-center gap-2">
        <b class="font-display text-sm leading-4 font-semibold tracking-wider whitespace-nowrap text-fg uppercase">
          {choice.name}
        </b>
        {#if choice.favoured}<Badge tone="success" size="sm">{choice.favoured}</Badge>{/if}
      </span>
      {#if choice.order === "district"}
        <span class="flex flex-wrap items-center gap-x-1.5">
          Room for any building <PeopleCount count={choice.housing} prefix="· houses" />
        </span>
      {:else}
        {#if does}<span class="leading-4">{does}</span>{/if}
        <!-- what it changes every turn, once built -->
        <span class="flex flex-wrap items-center gap-x-1.5 font-display text-[13px] leading-4 font-semibold">
          <span class="inline-flex gap-1.5 text-success empty:hidden">
            <Amounts amounts={choice.output} sign={1} />
          </span>
          <span class="inline-flex text-success empty:hidden">
            <PeopleCount count={choice.housing} prefix="houses" />
          </span>
          <span class="inline-flex gap-1.5 text-danger empty:hidden">
            <Amounts amounts={choice.upkeep} sign={-1} />
          </span>
          <GridEffectText effect={choice.grid} />
        </span>
      {/if}
      <span class="flex items-center gap-1.5 font-display text-[13px] leading-4 font-semibold tabular-nums">
        <Amounts amounts={choice.cost} />
        <span>· {choice.turns} {choice.turns === 1 ? "turn" : "turns"}</span>
      </span>
    </span>
  </button>
{/snippet}

<!-- one the tile would take but for something: what it is, and what is in the way in place of its figures -->
{#snippet refused({ name, sprite, refusal }: Choice)}
  <div
    class="flex max-w-66 min-w-52 flex-1 items-center gap-2 rounded-tl-cut-md rounded-br-cut-md border border-dashed border-line-strong py-1.5 pr-3 pl-2 chamfer"
  >
    <BuildingThumb {sprite} {tint} size={40} ghost />
    <span class="flex min-w-0 flex-col gap-0.5 text-xs leading-4 text-fg-muted">
      <b class="font-display text-sm leading-4 font-semibold tracking-wider whitespace-nowrap uppercase">{name}</b>
      Not here: {refusal}
    </span>
  </div>
{/snippet}

<!-- What the tile can take, each a click away from being ordered. -->
<div class="flex flex-1 flex-wrap gap-2">
  {#each choices as choice (choiceKey(choice))}
    {#if choice.refusal !== undefined}
      {@render refused(choice)}
    {:else if unavailable !== null}
      <Tooltip content={unavailable}>{@render chip(choice)}</Tooltip>
    {:else}
      {@render chip(choice)}
    {/if}
  {/each}
</div>
