<script lang="ts" module>
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { SETTLEMENT_SPRITES, SETTLEMENT_STAGE_NAMES } from "../../../map/entities";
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
    tint: number;
    chain?: ConceptChain;
    /** Why no order can be given, as the button's tooltip; `null` lets it be. */
    unavailable?: string | null;
    onRaise: () => void;
  };
  const { settlement, tint, chain, unavailable = null, onRaise }: SettlementPeopleProps = $props();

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
  <h3 class="m-0 font-display text-fg-muted uppercase">{text}</h3>
{/snippet}

<!-- The people of a settlement: how many, what they need and pay, what keeps more from coming, and its next level. -->
<div class="people text-sm">
  <div class="summary">
    <div class="art"><EntityPortrait sprite={SETTLEMENT_SPRITES[level.stage]} {tint} width={190} height={219} /></div>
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

  <div class="housing">
    <div class="flex items-baseline justify-between gap-3">
      <ConceptTerm id="housing" text="Housing" {chain} />
      <span class={["figure", people.count > housing && "text-danger"]}>
        {formatQuantity(people.count)} of {formatQuantity(housing)}
      </span>
    </div>
    <div class="meter h-1.5 bg-line">
      <i
        class="block h-full"
        class:full={people.wants.includes("housing")}
        style:width="{housing > 0 ? Math.min((100 * people.count) / housing, 100) : 0}%"
      ></i>
    </div>
    <span class="text-xs text-fg-subtle tabular-nums">
      The {SETTLEMENT_STAGE_NAMES[level.stage].toLowerCase()}
      {formatQuantity(people.housing.level)} · districts {formatQuantity(people.housing.districts)} · buildings
      {formatQuantity(people.housing.buildings)}
    </span>
  </div>

  <div class="needs">
    {@render heading("They need, each turn")}
    {#each needs as { need, name, asked, had, short } (need)}
      <div class="need" class:short={short || had < asked}>
        <Icon name={need} size="sm" style="color: var(--color-resource-{need})" />
        <span class="text-fg-muted">{name}</span>
        {#if short && had === asked}<span class="text-xs text-warning">too little to spare</span>{/if}
        <span class={["figure", had < asked && "text-danger"]}>
          {formatQuantity(had)} of {formatQuantity(asked)}
        </span>
      </div>
    {/each}
  </div>

  <div class="taxes">
    {@render heading("They pay, each turn")}
    <div class="flex items-center gap-[5px]">
      <Icon name="credits" size="sm" style="color: var(--color-resource-credits)" />
      <span class="text-fg-muted">Taxes</span>
      <span class={["figure", (people.changes.credits ?? 0) > 0 && "text-success"]}>
        {formatChange(people.changes.credits ?? 0)}
      </span>
    </div>
  </div>

  <div class="upgrade border-t border-line">
    <SettlementUpgrade compact {settlement} {unavailable} {onRaise} />
  </div>
</div>

<style>
  .people > div {
    display: flex;
    flex-direction: column;
    padding: 8px 14px;
    gap: 4px;
  }
  .people .summary {
    position: relative;
    padding-right: 98px;
    background: linear-gradient(112deg, #fff6e1 40%, #f2d394);
    border-bottom: 1px solid #d5c19d;
    min-height: 98px;
    justify-content: center;
  }
  .art {
    position: absolute;
    right: 9px;
    top: 2px;
    width: 86px;
    height: 96px;
    display: grid;
    place-items: center;
    pointer-events: none;
    overflow: hidden;
  }
  .art > :global(*) {
    zoom: 0.44;
  }
  h3 {
    font: 700 11px/14px var(--font-display);
    letter-spacing: 0.1em;
  }
  .figure {
    font: 700 16px/20px var(--font-display);
    font-variant-numeric: tabular-nums;
    margin: auto 0 0;
  }
  .people .housing {
    background: linear-gradient(112deg, #18364b, #224c60);
    gap: 5px;
    padding-block: 9px;
    color: #fff4d9;
    --color-fg-subtle: #bedae2;
    --color-fg-muted: #c6e0e5;
    --color-danger: #ffa28c;
    --color-accent: #96e6e2;
    --color-line: #416478;
    border-bottom: 3px solid #ffca76;
    margin-bottom: 8px;
  }
  .meter {
    border-radius: 4px 0;
    overflow: hidden;
  }
  .meter i {
    background: #73d5c4;
  }
  .meter .full {
    background: #ffca76;
  }
  .people .needs {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    margin: 0 10px;
    padding: 0;
    gap: 5px;
    text-align: center;
  }
  .needs h3 {
    grid-column: 1/-1;
  }
  .need {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1px;
    font-size: 13px;
    border: 1px solid #d3c7ac;
    background: #fffaec;
    padding: 4px 0;
    border-radius: 9px 0;
    corner-shape: bevel;
  }
  .need.short {
    border-color: #c57b43;
    background: #ffe5c7;
  }
  .need :global(svg) {
    height: 19px;
    width: 19px;
  }
  .need .figure {
    font-size: 17px;
  }
  .people .taxes {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    padding-block: 6px;
  }
  .taxes .figure {
    background: #dceadb;
    padding: 1px 6px;
    border-radius: 5px 0;
  }
  .people .upgrade {
    padding-top: 6px;
  }
</style>
