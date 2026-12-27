<script lang="ts" module>
  import { type OddsTone, oddsText, oddsTone } from "../../../map/attackLook";
  import type { AttackView } from "../../state/combat";
  import { factorName, likeliest, refusalText } from "./attackText";

  // spelled out in full for Tailwind CSS to find them
  const ODDS_CLASSES: Record<OddsTone, string> = {
    success: "text-success",
    warning: "text-warning",
    danger: "text-danger",
  };
</script>

<script lang="ts">
  type AttackCardProps = { attack: Pick<AttackView, "forecast" | "refusal"> };
  const { attack }: AttackCardProps = $props();

  const forecast = $derived(attack.forecast);
  const losses = $derived(
    forecast && { ours: likeliest(forecast.attackerLoses), theirs: likeliest(forecast.defenderLoses) },
  );
</script>

<!-- What an attack would most likely come to, beside the enemy pointed at: the sheet has every chance. -->
<section
  class="w-50 rounded-tl-cut-lg rounded-br-cut-lg border border-line bg-surface/95 px-3 pt-1.5 pb-2 text-sm shadow-overlay chamfer"
  aria-label="Attack forecast"
>
  <div class="flex items-baseline justify-between font-display font-semibold">
    <h2 class="m-0 text-sm tracking-wider uppercase">Attack</h2>
    {#if forecast}
      <b class={["text-xl leading-6 font-bold tabular-nums", ODDS_CLASSES[oddsTone(forecast.odds)]]}>
        {oddsText(forecast.odds)}
      </b>
    {/if}
  </div>
  {#if forecast && losses}
    <p class="m-0 mb-1.5 text-xs text-fg-muted">
      {forecast.factors.map((factor) => `${factorName(factor)}\u00a0${oddsText(factor.shift)}`).join(", ")}
    </p>
    <dl class="m-0 grid grid-cols-[1fr_auto] gap-x-3 gap-y-0.5 [&>dd]:text-right">
      <dt class="text-fg-muted">You lose</dt>
      <dd class={["fig", losses.ours > losses.theirs && "text-danger"]}>{losses.ours}</dd>
      <dt class="text-fg-muted">They lose</dt>
      <dd class="fig">{losses.theirs}</dd>
      {#if forecast.destroyed > 0}
        <dt class="text-fg-muted">Destroyed</dt>
        <dd class="fig text-success">{forecast.destroyed}%</dd>
      {/if}
      <dt class="text-fg-muted">{forecast.cornered ? "All suppressed" : "They fall back"}</dt>
      {#if forecast.fallsBack > 0}
        <dd class="fig text-warning">{forecast.fallsBack}%</dd>
      {:else}
        <dd class="fig text-fg-muted">No</dd>
      {/if}
    </dl>
  {:else if attack.refusal !== null}
    <p class="m-0 text-xs text-fg-muted">{refusalText(attack.refusal)}</p>
  {/if}
</section>

<style lang="postcss">
  @reference "../../../../index.css";

  .fig {
    @apply m-0 font-display text-base leading-5 font-semibold tabular-nums;
  }
</style>
