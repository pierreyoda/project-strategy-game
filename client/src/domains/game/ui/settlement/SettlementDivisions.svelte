<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { SETTLEMENT_STAGE_NAMES, type SettlementStage, unitTypeName } from "../../../map/entities";
  import { formatQuantity } from "../../resources";
  import type { DivisionChoice, SettlementDivisions } from "../../state/divisions";
  import { shortfallText } from "../../state/stocks";
  import { lockText } from "../research/technologyText";
  import Amounts from "../building/Amounts.svelte";
  import OrderButton from "../building/OrderButton.svelte";
  import PeopleCount from "../building/PeopleCount.svelte";
  import WorksBar from "../building/WorksBar.svelte";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import UnitPortrait from "../UnitPortrait.svelte";
  import { raiseRefusal } from "./settlementText";

  type SettlementDivisionsProps = {
    divisions: SettlementDivisions;
    /** The level the settlement was raised to. */
    stage: SettlementStage;
    /** Whether it goes without electricity, and its works wait. */
    dark: boolean;
    /** The colour of the viewer's nation, for the marks of its divisions. */
    tint: number;
    chain?: ConceptChain;
    /** Why no order can be given, as the buttons' tooltip; `null` lets them be. */
    unavailable?: string | null;
    onRaise: (template: string) => void;
  };
  const { divisions, stage, dark, tint, chain, unavailable = null, onRaise }: SettlementDivisionsProps = $props();

  const { raising, recruits, from, choices } = $derived(divisions);
  const listed = new Intl.ListFormat("en", { type: "conjunction" });
  /** What it is short of, whoever is raised already: "360 more people and 15 more vehicles needed". */
  const needed = ({ missing, lacking, lock }: DivisionChoice): string | null => {
    if (lock) {
      // the rest is worth telling once it can be raised at all
      return lockText(lock);
    }
    const people = recruits && missing > 0 ? [`${formatQuantity(missing)} more people`] : [];
    const all = [...people, ...lacking.map(shortfallText)];
    return all.length > 0 ? `${listed.format(all)} needed` : null;
  };
  const nameOf = (level: SettlementStage) => SETTLEMENT_STAGE_NAMES[level].toLowerCase();
</script>

{#snippet heading(text: string)}
  <h3 class="m-0 font-display text-2xs font-semibold tracking-widest text-fg-subtle uppercase">{text}</h3>
{/snippet}

{#snippet title(type: string | null)}
  <b class="font-display text-base leading-5 font-semibold tracking-wider text-fg uppercase">{unitTypeName(type)}</b>
{/snippet}

{#snippet choiceOf(choice: DivisionChoice)}
  {@const refusal = raiseRefusal(divisions, choice)}
  <li class="flex items-center gap-2 border-t border-line py-2.5 first:border-t-0 first:pt-0">
    <UnitPortrait type={choice.type} {tint} />
    <div class="flex min-w-0 grow flex-col gap-0.5">
      {@render title(choice.type)}
      <span class="flex flex-wrap items-center gap-x-2.5 text-xs text-fg-muted tabular-nums">
        <span class="fact"><Icon name="health" size="xs" label="companies" />{choice.companies}</span>
        <span class="fact"><Icon name="movement" size="xs" label="movement" />{choice.movement}</span>
        <span class="fact"><Icon name="map" size="xs" label="sight" />{choice.sight}</span>
        <span class="inline-flex gap-1"><Amounts amounts={choice.upkeep} sign={-1} /> / turn</span>
        {#if choice.climbs}<span>Crosses mountains</span>{/if}
      </span>
      <span class="figures">
        <Amounts amounts={choice.cost} />
        <PeopleCount count={choice.people} />
        <span class="text-fg-subtle">{choice.turns} {choice.turns === 1 ? "turn" : "turns"}</span>
      </span>
      {#if needed(choice)}
        <span class="text-xs leading-4 text-fg-subtle tabular-nums">{needed(choice)}</span>
      {/if}
    </div>
    <OrderButton
      label="Raise"
      unavailable={unavailable ?? (choice.lock ? null : refusal)}
      cost={choice.cost}
      lock={choice.lock}
      lacking={choice.lacking}
      onclick={() => onRaise(choice.template)}
    />
  </li>
{/snippet}

<!-- The divisions a settlement raises out of its people: the one under way, who is left for more, and what each asks. -->
<div class="flex flex-col gap-4 text-sm">
  {#if raising}
    <section class="flex flex-col gap-2.5" aria-label="Being raised">
      {@render heading("Being raised")}
      <div class="flex items-center gap-3">
        <UnitPortrait type={raising.type} {tint} ghost />
        {@render title(raising.type)}
      </div>
      <WorksBar turnsLeft={raising.turnsLeft} turnsTotal={raising.turnsTotal} endsTurn={raising.endsTurn} />
      <p class={["m-0 text-[13px] leading-[18px]", dark ? "text-danger" : "text-fg-muted"]}>
        {dark
          ? "It waits: the settlement goes without electricity."
          : "It comes out in the settlement, or next to it. One at a time: the next can be ordered then."}
      </p>
    </section>
  {/if}

  <div class="flex flex-col gap-1.5">
    {@render heading("People to raise them from")}
    {#if recruits}
      <b class="font-display text-[28px] leading-8 font-semibold tabular-nums">{formatQuantity(recruits.count)}</b>
      <p class="m-0 text-[13px] leading-[18px] text-fg-muted tabular-nums">
        The {nameOf(stage)} keeps {formatQuantity(recruits.kept)} whatever it raises. Those who join a
        <ConceptTerm id="division" text="division" {chain} /> leave it for good.
      </p>
    {:else}
      <p class="m-0 text-[13px] leading-[18px] text-fg-muted">
        A {nameOf(stage)} raises no <ConceptTerm id="division" text="division" {chain} />{from === null
          ? "."
          : `: a ${nameOf(from)} does.`}
      </p>
    {/if}
  </div>

  <ul class="m-0 flex list-none flex-col border-t border-line p-0 pt-3">
    {#each choices as choice (choice.template)}
      {@render choiceOf(choice)}
    {/each}
  </ul>
</div>

<style>
  .fact {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }
  .figures {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    /* small arms by the thousand and four other figures fit on a line */
    gap: 2px 6px;
    font: 600 13px/16px var(--font-display);
    font-variant-numeric: tabular-nums;
    color: var(--color-fg-muted);
  }
</style>
