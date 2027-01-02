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

{#snippet card(c: DivisionChoice)}
  <article>
    <div class="portrait"><UnitPortrait type={c.type} {tint} /></div>
    <div class="identity">
      <h3>{unitTypeName(c.type)}</h3>
      <div class="facts">
        <span title="Companies"><Icon name="health" label="Companies" size="xs" />{c.companies}</span>
        <span title="Movement"><Icon name="movement" label="Movement" size="xs" />{c.movement}</span>
        <span title="Sight"><Icon name="map" label="Sight" size="xs" />{c.sight}</span>
        <span><Amounts amounts={c.upkeep} sign={-1} /> / turn</span>
      </div>
      {#if c.climbs}<small>Crosses mountains</small>{/if}
    </div>
    <div class="order">
      <OrderButton
        label="Raise"
        variant="primary"
        unavailable={unavailable ?? (c.lock ? null : raiseRefusal(divisions, c))}
        cost={c.cost}
        lock={c.lock}
        lacking={c.lacking}
        onclick={() => onRaise(c.template)}
      />
    </div>
    <div class="price">
      <Amounts amounts={c.cost} /><PeopleCount count={c.people} /><b>
        {c.turns}
        {c.turns === 1 ? "turn" : "turns"}
      </b>
    </div>
    {#if needed(c)}<p class="missing">{needed(c)}</p>{/if}
  </article>
{/snippet}
<div class="sheet">
  <header>
    <Icon name="population" size="lg" /><strong>{recruits ? formatQuantity(recruits.count) : "0"}</strong> Available
    recruits
    {#if recruits}<b>{formatQuantity(recruits.kept)} kept</b>{/if}
  </header>
  <p class="intro">
    {#if recruits}Recruits leave the {nameOf(stage)} for good to join a <ConceptTerm
        id="division"
        text="division"
        {chain}
      />.{:else}A {nameOf(stage)} raises no <ConceptTerm id="division" text="division" {chain} />. {#if from !== null}Requires
        a {nameOf(from)}.{/if}{/if}
  </p>
  {#if raising}
    <section aria-label="Being raised">
      <div class="active">
        <UnitPortrait type={raising.type} {tint} ghost />
        <div>
          Being raised
          <h3>{unitTypeName(raising.type)}</h3>
        </div>
      </div>
      <WorksBar {...raising} />
      <p class:text-danger={dark}>
        {dark
          ? "Waiting for electricity."
          : "Deploys here or next to the settlement. Only one division can be raised at a time."}
      </p>
    </section>
  {/if}
  <div class="strip">
    Raise a division<span>
      {choices.filter((c) => !unavailable && !c.lock && !raiseRefusal(divisions, c) && !c.lacking.length).length} of {choices.length}
      available
    </span>
  </div>
  {#each choices as c (c.template)}{@render card(c)}{/each}
</div>

<style>
  .sheet {
    font: 600 15px/1.15 var(--font-display);
    font-variant-numeric: tabular-nums;
    padding-bottom: 6px;
  }
  header,
  .strip,
  .active,
  .facts,
  .facts span,
  .price {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  header,
  .strip,
  .active {
    font-size: 12px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    font-weight: 700;
  }
  header {
    padding: 4px 12px;
    background: linear-gradient(110deg, #fff6e3, #f2d394);
    color: #75461e;
  }
  strong {
    font-size: 26px;
    color: #142e40;
    letter-spacing: 0;
  }
  header b,
  .strip span,
  .price b {
    margin-left: auto;
  }
  header b {
    border-left: 1px solid #b89764;
    padding-left: 9px;
  }
  p,
  small {
    font: 400 12px/16px var(--font-sans);
    margin: 0;
    color: var(--color-fg-muted);
  }
  .intro {
    padding: 4px 12px 5px;
  }
  .strip {
    background: #18374a;
    color: #fff4d8;
    padding: 5px 11px;
    border-bottom: 2px solid #ffca76;
  }
  .strip span,
  .active {
    color: #ffca76;
  }
  article,
  section {
    margin: 4px 6px 0;
    border: 1px solid #d6c9ae;
    background: #fff9ea;
    border-radius: 10px 0;
    corner-shape: bevel;
    overflow: hidden;
  }
  article {
    display: grid;
    grid-template-columns: 76px 1fr auto;
    align-items: center;
    column-gap: 0;
  }
  .portrait {
    display: grid;
    place-items: center;
    grid-row: 1/3;
    min-height: 67px;
    background: radial-gradient(ellipse at 48% 58%, #52778a, #17364b 80%);
    align-self: stretch;
  }
  h3 {
    margin: 0;
    font: 700 15px/17px var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.02em;
  }
  .facts {
    flex-wrap: wrap;
    gap: 2px 9px;
    margin-top: 2px;
    font-size: 13px;
    color: #456172;
  }
  .facts span {
    gap: 3px;
  }
  .order {
    padding-right: 7px;
  }
  .price,
  .missing {
    grid-column: 1/-1;
  }
  .price {
    padding: 3px 8px;
    background: #f3ead4;
    border-top: 1px solid #e1d5bc;
    grid-column: 2/-1;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 14px;
  }
  .price b {
    color: #80572d;
    text-transform: uppercase;
    font-size: 12px;
    letter-spacing: 0.05em;
  }
  .missing {
    color: var(--color-danger);
    padding: 4px 9px;
    background: #f9e1d0;
  }
  section {
    margin: 0 7px 7px;
    padding: 0 9px 7px;
  }
  .active {
    margin: 0 -9px 5px;
    background: #17384b;
    padding: 4px;
  }
  .active h3 {
    color: #fff4d8;
  }
  section p {
    margin-top: 5px;
  }
  section p.text-danger {
    color: var(--color-danger);
  }

  .identity {
    padding: 4px 0 4px 8px;
  }
  .portrait {
    position: relative;
    border-right: 2px solid #e6b96f;
  }
  .portrait:before {
    content: "";
    position: absolute;
    inset: 5px;
    border: 1px solid #ffffff26;
    clip-path: polygon(0 0, 25% 0, 25% 75%, 100% 75%, 100% 100%, 75% 100%, 75% 25%, 0 25%);
  }
  .portrait > :global(div) {
    transform: scale(1.23);
  }
</style>
