<script lang="ts">
  import type { LeaderMeta } from "../../session/protocol";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import { TRAIT_KIND_NAMES, effectLines } from "./effectText";

  type SettlementMayorProps = {
    mayor: LeaderMeta;
    /** The name of the settlement. */
    settlement: string;
    chain?: ConceptChain;
  };
  const { mayor, settlement, chain }: SettlementMayorProps = $props();
</script>

<!-- Who runs a settlement, and what their traits change of it: written from the effects the scenario gives them. -->
<div class="flex flex-col gap-4 text-sm">
  <div class="flex flex-col gap-1.5">
    <h3 class="m-0 font-display text-2xs font-semibold tracking-widest text-fg-subtle uppercase">
      Mayor of {settlement}
    </h3>
    <b class="font-display text-[28px] leading-8 font-semibold">{mayor.name}</b>
    <p class="m-0 text-[13px] leading-[18px] text-fg-muted">
      What a <ConceptTerm id="mayor" text="mayor" {chain} /> changes is already in every price and figure shown for {settlement}.
    </p>
  </div>

  {#each mayor.traits as { id, name, kind, effects } (id)}
    <section class="flex flex-col gap-1.5 border-t border-line pt-3.5" aria-label={name}>
      <div class="flex items-baseline justify-between gap-3">
        <h4 class="m-0 font-display text-lg leading-6 font-semibold">{name}</h4>
        <span class="text-xs text-fg-subtle">{TRAIT_KIND_NAMES[kind]}</span>
      </div>
      <ul class="m-0 flex list-none flex-col gap-1 p-0">
        {#each effectLines(effects) as { change, what, good } (`${change} ${what}`)}
          <li class="flex items-baseline gap-2.5">
            <span class={["change", good ? "text-success" : "text-danger"]}>{change}</span>
            <span class="text-fg-muted">{what}</span>
          </li>
        {/each}
      </ul>
    </section>
  {/each}
</div>

<style>
  /* as wide as the longest of them, "+2 points", for what they change to line up */
  .change {
    flex: none;
    width: 70px;
    font: 600 15px/20px var(--font-display);
    font-variant-numeric: tabular-nums;
  }
</style>
