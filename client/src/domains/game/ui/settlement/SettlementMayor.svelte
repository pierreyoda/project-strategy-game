<script lang="ts">
  import type { LeaderMeta } from "../../session/protocol";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import LeaderPortrait from "../leaders/LeaderPortrait.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import { TRAIT_KIND_NAMES, effectLines } from "./effectText";

  type SettlementMayorProps = {
    mayor: LeaderMeta;
    seed: number;
    tint: number;
    /** The name of the settlement. */
    settlement: string;
    chain?: ConceptChain;
  };
  const { mayor, settlement, chain, seed, tint }: SettlementMayorProps = $props();
</script>

<!-- Who runs a settlement, and what their traits change of it: written from the effects the scenario gives them. -->
<div class="profile">
  <header>
    <div class="portrait"><LeaderPortrait {seed} leader={mayor} {tint} /></div>
    <div class="identity">
      <h3>Mayor of {settlement}</h3>
      <b>{mayor.name}</b>
    </div>
  </header>
  <p class="text-fg-muted">
    What a <ConceptTerm id="mayor" text="mayor" {chain} /> changes is already in every price and figure shown for {settlement}.
  </p>
  {#each mayor.traits as { id, name, kind, effects } (id)}
    <section aria-label={name}>
      <div class="flex justify-between gap-3">
        <h4>{name}</h4>
        <span>{TRAIT_KIND_NAMES[kind]}</span>
      </div>
      <ul class="m-0 list-none">
        {#each effectLines(effects) as { change, what, good } (`${change} ${what}`)}
          <li class="flex">
            <span class={["change", good ? "text-success" : "text-danger"]}>{change}</span>
            <span class="text-fg-muted">{what}</span>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
</div>

<style>
  .profile {
    padding-bottom: 8px;
  }
  header {
    display: grid;
    grid-template-columns: 104px minmax(0, 1fr);
    align-items: center;
    background:
      repeating-radial-gradient(circle at 52px 50%, transparent 0 15px, #ffffff14 16px 17px),
      linear-gradient(120deg, #18374b, #24586b);
    border-bottom: 3px solid #ffc877;
    font: 600 26px/1.04 var(--font-display);
  }
  .portrait {
    height: 97px;
    display: grid;
    place-items: center;
    overflow: hidden;
  }
  .portrait :global(canvas) {
    transform: scale(1.42);
  }
  .identity {
    padding: 7px 10px 7px 5px;
    overflow-wrap: anywhere;
  }
  h3 {
    margin: 0 0 4px;
    color: #ffcb7c;
    font-size: 12px;
    letter-spacing: 0.13em;
    text-transform: uppercase;
  }
  b {
    display: block;
    color: #fff4d8;
    font-weight: 600;
  }
  b:after {
    content: "";
    display: block;
    width: 48px;
    height: 3px;
    background: #ffca76;
    margin-top: 8px;
    transform: skewX(-35deg);
  }
  p {
    background: #f6e8ca;
    padding: 4px 12px;
    margin: 0;
    font-size: 12px;
    line-height: 16px;
  }
  section {
    margin: 5px 7px 0;
    padding: 0;
    overflow: hidden;
    border: 1px solid #d6c9ae;
    background: #fffaec;
    border-radius: 10px 0;
    corner-shape: bevel;
  }
  section > div {
    align-items: center;
    background: linear-gradient(110deg, #f6dfac, #fff5db);
    padding: 3px 9px;
    border-bottom: 1px solid #e4d6b7;
  }
  h4 {
    margin: 0;
    overflow-wrap: anywhere;
    font: 700 17px/20px var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }
  section > div span {
    font: 700 11px var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.09em;
    background: #19384c;
    color: #ffda90;
    padding: 2px 7px;
    border-radius: 5px 0;
    corner-shape: bevel;
  }
  ul {
    padding: 2px 9px;
  }
  li {
    padding: 2px 0;
    align-items: center;
    gap: 9px;
    font: 400 13px/17px var(--font-sans);
  }
  li + li {
    border-top: 1px solid #eadfc8;
  }
  .change {
    flex: none;
    min-width: 70px;
    font-variant-numeric: tabular-nums;
    text-align: center;
    background: #d7eadd;
    border-radius: 6px 0;
    corner-shape: bevel;
    font: 700 15px/21px var(--font-display);
  }
  .change.text-danger {
    background: #f8dfcd;
  }
</style>
