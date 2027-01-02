<script lang="ts">
  import type { TierMeta } from "../../session/protocol";
  import { bonusTexts } from "../experienceText";
  import TierChevrons from "../TierChevrons.svelte";

  type TierBreakdownProps = {
    /** Those of the scenario, in the order units climb them. */
    tiers: readonly TierMeta[];
  };
  const { tiers }: TierBreakdownProps = $props();
</script>

<!-- Under the card of experience: every tier, what it takes to get there and all it gives. -->
<dl class="m-0 mt-1.5 border-t border-line">
  {#each tiers as { id, name, from, chevrons, bonuses } (id)}
    {@const gives = bonusTexts(bonuses)}
    <div class="border-b border-line py-1 last:border-b-0">
      <dt class="flex items-center gap-1.5 font-display text-[15px] leading-5 font-semibold text-fg">
        {name}
        <TierChevrons count={chevrons} class="h-3 w-auto text-warning" />
        <span class="ml-auto text-[13px] text-fg-subtle tabular-nums">{from}</span>
      </dt>
      {#if gives.length > 0}
        <dd class="m-0 text-xs leading-4">{gives.join(", ")}</dd>
      {/if}
    </div>
  {/each}
</dl>
