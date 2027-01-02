<script lang="ts" module>
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { type OddsTone, oddsText, oddsTone } from "../../../map/attackLook";
  import type { AttackView } from "../../state/combat";
  import { factorName, likeliest, refusalText, truceText } from "./attackText";

  // spelled out in full for Tailwind CSS to find them
  const ODDS_CLASSES: Record<OddsTone, string> = {
    success: "text-success",
    warning: "text-warning",
    danger: "text-danger",
  };
</script>

<script lang="ts">
  type AttackCardProps = { attack: Pick<AttackView, "forecast" | "refusal" | "truce"> };
  const { attack }: AttackCardProps = $props();

  const forecast = $derived(attack.forecast);
  const losses = $derived(
    forecast && { ours: likeliest(forecast.attackerLoses), theirs: likeliest(forecast.defenderLoses) },
  );
</script>

<!-- What an attack would most likely come to, beside the enemy pointed at: the sheet has every chance. -->
<div class="forecast ivory">
  <div class="swords"><Icon name="attack" /></div>
  <section class="rounded-tl-cut-lg rounded-br-cut-lg text-sm chamfer" aria-label="Attack forecast">
    <div class="flex justify-between font-display font-semibold">
      <h2 class="m-0 text-sm tracking-wider uppercase">Attack</h2>
      {#if forecast}
        <b class={["text-xl leading-6 font-bold tabular-nums", ODDS_CLASSES[oddsTone(forecast.odds)]]}>
          {oddsText(forecast.odds)}
        </b>
      {/if}
    </div>
    {#if forecast && losses}
      <p>
        {forecast.factors.map((factor) => `${factorName(factor)}\u00a0${oddsText(factor.shift)}`).join(", ")}
      </p>
      <dl class="m-0 grid [&>dd]:text-right">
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
      {#if attack.truce !== null}
        <p class="truce">{truceText(attack.truce)}</p>
      {/if}
    {:else if attack.refusal !== null}
      <p>{refusalText(attack.refusal)}</p>
    {/if}
  </section>
</div>

<style lang="postcss">
  @reference "../../../../index.css";

  .fig {
    @apply m-0 font-display leading-5 font-semibold tabular-nums;
  }
  .forecast {
    position: relative;
    pointer-events: none;
    filter: drop-shadow(0 5px 7px #091c32aa);
    font-family: var(--font-sans);
    font-weight: 400;
    border-radius: 13px 0;
    corner-shape: bevel;
  }
  .forecast::before {
    content: "";
    position: absolute;
    left: var(--tip-left, -9px);
    top: clamp(12px, var(--tip-y, calc(100% - 26px)), calc(100% - 12px));
    transform: translateY(-50%) scaleX(var(--tip-direction, 1));
    border: 9px solid transparent;
    border-left: 0;
    border-right-color: var(--color-ivory);
  }
  .swords {
    position: absolute;
    top: 13px;
    left: 13px;
    color: var(--color-amber);
    z-index: 1;
  }
  section {
    width: 214px;
    padding: 0;
    overflow: hidden;
    border: 1px solid #142d40;
    box-shadow: none;
    background: transparent;
  }
  section > div {
    position: relative;
    isolation: isolate;
    align-items: center;
    padding: 0 12px 0 37px;
    height: 43px;
    color: var(--color-ivory);
    border-bottom: 2px solid var(--color-amber);
    --color-success: #96eddb;
    --color-danger: #ff9984;
    --color-warning: #ffd390;
  }
  h2 {
    font: 700 17px var(--font-display);
    letter-spacing: 0.09em;
  }
  b {
    font-size: 21px;
  }
  p {
    padding: 4px 10px;
    margin: 0;
    background: #eee3ca;
    color: #364f5c;
    font: 600 13px/16px var(--font-display);
  }
  .truce {
    background: #f5e1b9;
    color: var(--color-danger);
  }
  dl {
    padding: 4px 10px;
    align-items: center;
    font-size: 13px;
  }
  dd {
    font-size: 17px;
  }
  section > div {
    background:
      radial-gradient(circle at calc(100% - 29px) 57%, #ffe4a8 0 20px, transparent 21px),
      linear-gradient(112deg, #102d40 23%, #458295 65%, #e0ab77);
  }
  section > div::before {
    content: "";
    position: absolute;
    inset: 0;
    background: #142d40be;
    clip-path: polygon(0 57%, 23% 76%, 44% 34%, 59% 69%, 72% 45%, 93% 70%, 100% 52%, 100% 100%, 0 100%);
    z-index: -1;
  }
  b {
    display: grid;
    place-items: center;
    background: #142d40;
    border: 1px solid #ffd390;
    border-radius: 50%;
    width: 34px;
    height: 34px;
  }
  dl {
    grid-template-columns: 1fr auto 1fr auto;
    column-gap: 5px;
    row-gap: 3px;
  }
  dt:nth-of-type(2) {
    border-left: 1px solid var(--color-line);
    padding-left: 10px;
  }
  dt:nth-of-type(n + 3) {
    grid-column: 1/4;
  }
  dd:first-of-type {
    padding-right: 7px;
  }
  dt:nth-of-type(3),
  dd:nth-of-type(3) {
    border-top: 1px solid var(--color-line);
    padding-top: 2px;
  }
</style>
