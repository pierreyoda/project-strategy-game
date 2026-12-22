<script lang="ts" module>
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import { SETTLEMENT_STAGE_NAMES } from "../../../map/entities";
  import { formatChange, formatQuantity } from "../../resources";
  import type { Need } from "../../session/protocol";
  import { type Inhabited, housedBy } from "../../state/people";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import { growthText } from "./settlementText";
  import SettlementUpgrade from "./SettlementUpgrade.svelte";

  const NEEDS = [
    { need: "food", name: "Food" },
    { need: "water", name: "Water" },
    { need: "electricity", name: "Electricity" },
  ] as const satisfies readonly { need: Need & IconName; name: string }[];
</script>

<script lang="ts">
  type SettlementPeopleProps = {
    settlement: Inhabited & { dark: boolean };
    chain?: ConceptChain;
    /** Why no order can be given, as the button's tooltip; `null` lets it be. */
    unavailable?: string | null;
    onRaise: () => void;
  };
  const { settlement, chain, unavailable = null, onRaise }: SettlementPeopleProps = $props();

  const { people, level, dark } = $derived(settlement);
  const housing = $derived(housedBy(people.housing));
  const growth = $derived(growthText(people));

  /** What they ask for each turn, whether they have it, and whether there is too little of it to grow on. */
  const needs = $derived(
    NEEDS.map(({ need, name }) => {
      const asked = need === "electricity" ? level.electricity : (people.meals[need] ?? 0);
      const without = need === "electricity" ? dark : people.starving;
      return { need, name, asked, had: without ? 0 : asked, short: people.wants.includes(need) };
    }),
  );
  const TONES = { good: "text-fg-muted", warning: "text-warning", danger: "text-danger" } as const;
</script>

{#snippet heading(text: string)}
  <h3 class="m-0 font-display text-2xs font-semibold tracking-widest text-fg-subtle uppercase">{text}</h3>
{/snippet}

<!-- The people of a settlement: how many, what they need and pay, what keeps more from coming, and its next level. -->
<div class="flex flex-col gap-4 text-sm">
  <div class="flex flex-col gap-1.5">
    {@render heading(SETTLEMENT_STAGE_NAMES[level.stage])}
    <div class="flex items-baseline gap-2.5 font-display font-semibold tabular-nums">
      <b class="text-[28px] leading-8">{formatQuantity(people.count)}</b>
      <span
        class={["text-lg", people.change > 0 ? "text-success" : people.change < 0 ? "text-danger" : "text-fg-subtle"]}
      >
        {formatChange(people.change)}
      </span>
      <span class="font-sans text-xs font-normal text-fg-subtle">next turn</span>
    </div>
    <p class={["m-0 text-[13px] leading-[18px]", TONES[growth.tone]]}>{growth.text}</p>
  </div>

  <div class="flex flex-col gap-1.5">
    <div class="flex items-baseline justify-between gap-3">
      <ConceptTerm id="housing" text="Housing" {chain} />
      <span class={["figure", people.count > housing && "text-danger"]}>
        {formatQuantity(people.count)} of {formatQuantity(housing)}
      </span>
    </div>
    <div class="h-1.5 bg-line">
      <i
        class={["block h-full", people.wants.includes("housing") ? "bg-warning" : "bg-accent"]}
        style:width="{housing > 0 ? Math.min((100 * people.count) / housing, 100) : 0}%"
      ></i>
    </div>
    <span class="text-xs text-fg-subtle tabular-nums">
      The {SETTLEMENT_STAGE_NAMES[level.stage].toLowerCase()}
      {formatQuantity(people.housing.level)} · districts {formatQuantity(people.housing.districts)} · buildings
      {formatQuantity(people.housing.buildings)}
    </span>
  </div>

  <div class="flex flex-col gap-1">
    {@render heading("They need, each turn")}
    {#each needs as { need, name, asked, had, short } (need)}
      <div class="flex items-center gap-2">
        <Icon name={need} size="sm" style="color: var(--color-resource-{need})" />
        <span class="text-fg-muted">{name}</span>
        {#if short && had === asked}<span class="text-xs text-warning">too little to spare</span>{/if}
        <span class={["figure ml-auto", had < asked && "text-danger"]}>
          {formatQuantity(had)} of {formatQuantity(asked)}
        </span>
      </div>
    {/each}
  </div>

  <div class="flex flex-col gap-1">
    {@render heading("They pay, each turn")}
    <div class="flex items-center gap-2">
      <Icon name="credits" size="sm" style="color: var(--color-resource-credits)" />
      <span class="text-fg-muted">Taxes</span>
      <span class={["figure ml-auto", (people.changes.credits ?? 0) > 0 && "text-success"]}>
        {formatChange(people.changes.credits ?? 0)}
      </span>
    </div>
  </div>

  <div class="border-t border-line pt-3.5">
    <SettlementUpgrade {settlement} {unavailable} {onRaise} />
  </div>
</div>

<style>
  .figure {
    font: 600 15px/20px var(--font-display);
    font-variant-numeric: tabular-nums;
  }
</style>
