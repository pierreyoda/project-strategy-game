<script lang="ts">
  import ProgressBar from "../../../shared/ui/ProgressBar.svelte";
  import type { ExperienceView } from "../state/experience";
  import type { ConceptChain } from "./concepts/chain.svelte";
  import ConceptTerm from "./concepts/ConceptTerm.svelte";
  import { aheadText, bonusTexts } from "./experienceText";
  import TierChevrons from "./TierChevrons.svelte";

  const {
    experience,
    points,
    weighing,
    chain,
  }: {
    experience: ExperienceView;
    points: number;
    weighing: boolean;
    chain?: ConceptChain;
  } = $props();
  const tier = $derived(experience.tier);
  const benefits = $derived(bonusTexts(tier.bonuses).join(", "));
  const stats = $derived(
    [
      { name: "Attack", value: tier.bonuses.attack },
      { name: "Defence", value: tier.bonuses.defence },
      { name: "Recovery", value: tier.bonuses.recovery },
      { name: "Move", value: tier.bonuses.movement },
      { name: "Sight", value: tier.bonuses.sight },
    ].filter(({ value }) => value > 0),
  );
</script>

<div class="rank">
  <TierChevrons count={tier.chevrons} />
  <div class="summary">
    <div class="row">
      <strong><ConceptTerm id="experience" text={tier.name} {chain} /></strong>
      <span>{points} XP · {aheadText(experience)}</span>
    </div>
    <ProgressBar
      value={experience.learned}
      max={experience.asked}
      change={weighing && experience.next ? -(experience.dilution?.points ?? 0) : 0}
      tone="amber"
      height={5}
      label="Experience"
      valueText="{tier.name}, {points} XP, {aheadText(experience)}"
    />
    <div class="row bonuses" title={benefits || undefined}>
      {#each stats as { value, name } (name)}
        <span><b>+{value}</b> {name}</span>
      {:else}
        {benefits || "No rank bonuses"}
      {/each}
    </div>
    {#if stats.length && benefits}<span class="sr-only">{benefits}</span>{/if}
  </div>
</div>

<style>
  .rank {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 5px 13px;
    min-height: 60px;
    background: linear-gradient(110deg, #f3e5c4, #fff6e2 65%);
    color: #102d40;
    font: 600 13px/1.15 var(--font-display);
  }
  .rank :global(svg) {
    flex: none;
  }
  .summary {
    flex: 1;
    min-width: 0;
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 0 6px;
    flex-wrap: wrap;
  }
  strong {
    font-size: 17px;
    letter-spacing: 0.6px;
    text-transform: uppercase;
  }
  strong :global(button) {
    color: inherit;
    letter-spacing: inherit;
    text-transform: inherit;
  }
  .summary :global([role="progressbar"]) {
    background: #1a3b5126;
    border: none;
    border-radius: 1px;
    margin: 1px 0 3px;
    --color-amber: linear-gradient(90deg, #d48724, #ffbd55);
  }
  .bonuses {
    font: 500 13px/1.15 var(--font-sans);
  }
  b {
    font: 700 15px/1.15 var(--font-display);
    color: #086977;
  }
</style>
