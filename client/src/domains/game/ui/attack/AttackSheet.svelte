<script lang="ts" module>
  import Button from "../../../../shared/ui/Button.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import { type OddsTone, oddsText, oddsTone } from "../../../map/attackLook";
  import { unitTypeName } from "../../../map/entities";
  import { type NationSides, cssColor, ownerColor } from "../../nations";
  import type { LossChance } from "../../session/protocol";
  import type { AttackView } from "../../state/combat";
  import type { UnitView } from "../../state/worldState";
  import CompanyDots from "../CompanyDots.svelte";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import TierChevrons from "../TierChevrons.svelte";
  import UnitPortrait from "../UnitPortrait.svelte";
  import { type Fate, factorName, fatesOf, refusalText, remarksOf, truceText } from "./attackText";
  import ChanceBar from "./ChanceBar.svelte";

  // spelled out in full for Tailwind CSS to find them
  const ODDS_CLASSES: Record<OddsTone, string> = {
    success: "text-success",
    warning: "text-warning",
    danger: "text-danger",
  };
  const FATE_COLORS: Record<Fate["kind"], string> = {
    destroyed: "var(--color-danger)",
    fallsBack: "var(--color-warning)",
    cornered: "var(--color-warning)",
    holds: "var(--color-line-strong)",
  };

  /** So many companies lost, in the colour of who loses them: the more, the brighter. */
  const lossesOf = (chances: readonly LossChance[], color: number) =>
    chances.map(({ companies, percent }, step) => ({
      name: `${companies}`,
      percent,
      color: `color-mix(in oklab, ${cssColor(color)} ${40 + (60 * (step + 1)) / chances.length}%, var(--color-ground))`,
    }));
</script>

<script lang="ts">
  type AttackSheetProps = {
    attack: AttackView;
    /** Those of the world, for the colors of the two. */
    nations?: NationSides;
    chain?: ConceptChain;
    /** Why no order can be given, as the button's tooltip; `null` lets it be. */
    unavailable?: string | null;
    onAttack: () => void;
    onClose: () => void;
  };
  const { attack, nations = [], chain, unavailable = null, onAttack, onClose }: AttackSheetProps = $props();

  const { attacker, target } = $derived(attack);
  const forecast = $derived(attack.forecast);
  const refusal = $derived(attack.refusal === null ? unavailable : refusalText(attack.refusal));
  const remarks = $derived(forecast ? remarksOf(forecast, attacker.movementLeft) : []);
</script>

{#snippet side(unit: UnitView, counts: string, figure: number | null)}
  <div class="side flex flex-col items-center text-center">
    <div class="portrait"><UnitPortrait type={unit.type} tint={ownerColor(nations, unit.owner)} /></div>
    <div class="companies"><CompanyDots strength={unit.strength} size="sm" /></div>
    <span class="text-xs leading-4 text-fg-muted">{unitTypeName(unit.type)}</span>
    {#if unit.tier && unit.tier.chevrons > 0}
      <span class="inline-flex items-center gap-1 text-xs leading-4 font-semibold text-fg">
        <TierChevrons count={unit.tier.chevrons} class="h-3 w-auto text-amber" />{unit.tier.name}
      </span>
    {/if}
    {#if figure !== null}
      <span class="font-display text-xs font-semibold tracking-wide text-fg-subtle">
        {counts} <b class="text-base leading-5 text-fg tabular-nums">{figure}</b>
      </span>
    {/if}
  </div>
{/snippet}

<!-- Everything an attack of the selected unit's could come to, and the order. -->
<section class="ivory text-sm" aria-label="Attack forecast">
  <header class="flex items-center justify-between py-1 pr-1.5 text-ivory">
    <h2 class="font-display font-bold uppercase">Attack forecast</h2>
    <Button size="sm" variant="ghost" icon="close" aria-label="Close the forecast" onclick={onClose} />
  </header>
  <div class="matchup flex justify-between">
    {@render side(attacker, "Attack", forecast?.attack ?? null)}
    {#if forecast}
      <div class="odds flex flex-col items-center">
        <b
          class={[
            "font-display text-[34px] leading-[34px] font-bold tabular-nums",
            ODDS_CLASSES[oddsTone(forecast.odds)],
          ]}
        >
          {oddsText(forecast.odds)}
        </b>
        <span class="font-display text-xs font-semibold tracking-wider text-fg-subtle uppercase">
          <ConceptTerm id="attack" text="Odds" {chain} />
        </span>
      </div>
    {/if}
    {@render side(target, "Defence", forecast?.defence ?? null)}
  </div>

  {#if forecast}
    <dl class="m-0 grid grid-cols-[1fr_auto] gap-x-3 border-t border-line">
      {#each forecast.factors as factor (factor.factor)}
        <dt class="text-fg-muted">
          {factorName(factor)}{factor.factor === "strength" ? ` ${forecast.attack} against ${forecast.defence}` : ""}
        </dt>
        <dd
          class={[
            "m-0 text-right font-display text-base leading-5 font-semibold tabular-nums",
            factor.shift > 0 ? "text-success" : factor.shift < 0 ? "text-danger" : "text-fg-muted",
          ]}
        >
          {oddsText(factor.shift)}
        </dd>
      {/each}
    </dl>
    <div class="results flex flex-col border-t border-line">
      <ChanceBar label="You lose" chances={lossesOf(forecast.attackerLoses, ownerColor(nations, attacker.owner))} />
      <ChanceBar label="They lose" chances={lossesOf(forecast.defenderLoses, ownerColor(nations, target.owner))} />
      <div class="outcome">
        <ChanceBar
          label="Outcome"
          chances={fatesOf(forecast).map(({ kind, label, percent }) => ({
            name: label,
            percent,
            color: FATE_COLORS[kind],
          }))}
        />
      </div>
      {#if attack.truce !== null}
        <p class="m-0 text-xs font-semibold text-danger">{truceText(attack.truce)}</p>
      {/if}
      {#each remarks as remark (remark)}
        <p class="m-0 text-xs text-fg-subtle">{remark}</p>
      {/each}
    </div>
  {:else if attack.refusal !== null}
    <p class="m-0 border-t border-line px-3 py-2.5 text-fg-muted">{refusalText(attack.refusal)}</p>
  {/if}

  <footer class="flex border-t border-line">
    <Tooltip content={refusal ?? undefined} focusable={refusal !== null} class="grow">
      <Button variant="danger" icon="attack" class="w-full" disabled={refusal !== null} onclick={onAttack}>
        Attack
      </Button>
    </Tooltip>
  </footer>
</section>

<style>
  section {
    width: 510px;
    max-width: 100%;
    container-type: inline-size;
    overflow: auto;
    max-height: calc(100dvh - var(--spacing-toolbar) - 32px);
    scrollbar-width: thin;
    border: 1px solid #142d40;
    border-radius: 14px 0;
    corner-shape: bevel;
    box-shadow: 0 6px 20px #06182877;
    font-variant-numeric: tabular-nums;
  }
  header,
  footer {
    background: #142d40;
    --color-fg-muted: #b7d1dc;
    --color-surface-raised: #214458;
    --color-fg: #fff4db;
  }
  header {
    padding-left: 16px;
    min-height: 36px;
    border: 0;
  }
  header h2 {
    font-size: 17px;
    letter-spacing: 0.09em;
  }
  .matchup {
    position: relative;
    isolation: isolate;
    align-items: center;
    padding: 11px 12px 7px;
    background:
      radial-gradient(circle at 50% 50%, #ffe4a8 0 41px, transparent 42px),
      linear-gradient(115deg, #144760, #669caa 38%, #e0ab77 65%, #843d34);
    border-bottom: 3px solid var(--color-amber);
    --color-fg-muted: #fff4db;
    --color-fg-subtle: #beeaf6;
    --color-fg: white;
  }
  .matchup::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    background: #142d40;
    clip-path: polygon(
      0 26%,
      15% 44%,
      25% 35%,
      42% 60%,
      53% 54%,
      68% 38%,
      80% 47%,
      92% 30%,
      100% 43%,
      100% 100%,
      0 100%
    );
  }
  .side {
    width: 36%;
    gap: 2px;
  }
  .side > .portrait {
    transform: scale(1.55) translateY(-2px);
    margin-bottom: 6px;
  }
  .side > span {
    font: 700 15px/18px var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.025em;
  }
  .side b {
    font-size: 19px;
  }
  .side:last-child > .portrait {
    scale: -1 1;
  }
  .odds {
    justify-content: center;
    width: 70px;
    height: 70px;
    border-radius: 50%;
    background: #102d40;
    box-shadow:
      0 0 0 2px #ffd390,
      0 0 0 6px #142d4055;
    --color-success: #96eddb;
    --color-danger: #ff9984;
    --color-warning: #ffd390;
    --color-accent: #a3e6ee;
  }
  dl {
    padding: 6px 16px;
    align-items: center;
    background: #eee3ca;
    row-gap: 0;
  }
  dt {
    font-size: 13px;
  }
  .results {
    padding: 8px 16px 7px;
    gap: 4px;
  }

  footer :global(button) {
    height: 34px;
    background: #a03e2d;
    color: #fff4db;
    border-color: #cf7255;
    letter-spacing: 0.1em;
  }
  footer :global(button):enabled:hover {
    filter: brightness(1.18);
  }
  .results > p {
    line-height: 1.32;
  }
  .results > p:first-of-type {
    border-top: 1px solid var(--color-line);
    margin-top: 3px;
    padding-top: 6px;
  }
  footer {
    padding: 6px 12px;
  }

  .side > .companies {
    --color-warning: #ffcb83;
  }
  @container (min-width: 478px) {
    .side {
      display: grid;
      grid-template-columns: 1fr 1fr;
      justify-items: center;
      align-items: center;
      width: 38%;
      row-gap: 1px;
    }
    .side > .portrait {
      transform: scale(1.38);
      margin: 0 0 5px;
    }
    .side:last-child > .portrait {
      grid-column: 2;
      grid-row: 1;
    }
    .side > span {
      grid-column: 1/-1;
    }
    .side > .companies {
      background: #102d40df;
      padding: 5px;
      border-radius: 6px 0;
      corner-shape: bevel;
    }
    dl {
      display: flex;
      align-items: center;
      justify-content: center;
      flex-wrap: wrap;
      column-gap: 5px;
      padding: 7px 8px;
    }
    dd:not(:last-child) {
      padding-right: 12px;
      margin-right: 7px;
      border-right: 1px solid #142d4038;
    }
    .results {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 6px 18px;
    }
    .outcome,
    .results > p {
      grid-column: 1/-1;
    }
  }
  @container (width < 478px) {
    .side > span {
      font-size: 12px;
    }
  }
</style>
