<script lang="ts" module>
  import Button from "../../../../shared/ui/Button.svelte";
  import Panel from "../../../../shared/ui/Panel.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import { type OddsTone, oddsText, oddsTone } from "../../../map/attackLook";
  import { unitTypeName } from "../../../map/entities";
  import { nationColor, nationCssColor } from "../../nations";
  import type { LossChance } from "../../session/protocol";
  import type { AttackView } from "../../state/combat";
  import type { UnitView } from "../../state/worldState";
  import CompanyDots from "../CompanyDots.svelte";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import UnitPortrait from "../UnitPortrait.svelte";
  import { type Fate, factorName, fatesOf, refusalText, remarksOf } from "./attackText";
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
  const lossesOf = (chances: readonly LossChance[], nation: number) =>
    chances.map(({ companies, percent }, step) => ({
      name: `${companies}`,
      percent,
      color: `color-mix(in oklab, ${nationCssColor(nation)} ${40 + (60 * (step + 1)) / chances.length}%, var(--color-ground))`,
    }));
</script>

<script lang="ts">
  type AttackSheetProps = {
    attack: AttackView;
    chain?: ConceptChain;
    /** Why no order can be given, as the button's tooltip; `null` lets it be. */
    unavailable?: string | null;
    onAttack: () => void;
    onClose: () => void;
  };
  const { attack, chain, unavailable = null, onAttack, onClose }: AttackSheetProps = $props();

  const { attacker, target } = $derived(attack);
  const forecast = $derived(attack.forecast);
  const refusal = $derived(attack.refusal === null ? unavailable : refusalText(attack.refusal));
  const remarks = $derived(forecast ? remarksOf(forecast, attacker.movementLeft) : []);
</script>

{#snippet side(unit: UnitView, counts: string, figure: number | null)}
  <div class="flex w-20 flex-col items-center gap-1 text-center">
    <UnitPortrait type={unit.type} tint={nationColor(unit.owner)} />
    <CompanyDots strength={unit.strength} size="sm" />
    <span class="text-xs leading-4 text-fg-muted">{unitTypeName(unit.type)}</span>
    {#if figure !== null}
      <span class="font-display text-xs font-semibold tracking-wide text-fg-subtle">
        {counts} <b class="text-base leading-5 text-fg tabular-nums">{figure}</b>
      </span>
    {/if}
  </div>
{/snippet}

<!-- Everything an attack of the selected unit's could come to, and the order. -->
<Panel variant="glass" padding="none" class="w-72 text-sm" title="Attack forecast">
  {#snippet actions()}
    <Button size="sm" variant="ghost" icon="close" aria-label="Close the forecast" onclick={onClose} />
  {/snippet}

  <div class="flex items-start justify-between px-3 pt-2.5 pb-2">
    {@render side(attacker, "Attack", forecast?.attack ?? null)}
    {#if forecast}
      <div class="flex flex-col items-center">
        <b
          class={["font-display text-[40px] leading-11 font-bold tabular-nums", ODDS_CLASSES[oddsTone(forecast.odds)]]}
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
    <dl class="m-0 grid grid-cols-[1fr_auto] gap-x-3 gap-y-0.5 border-t border-line px-3 py-2">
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
    <div class="flex flex-col gap-2 border-t border-line px-3 pt-2 pb-3">
      <ChanceBar label="You lose" chances={lossesOf(forecast.attackerLoses, attacker.owner)} />
      <ChanceBar label="They lose" chances={lossesOf(forecast.defenderLoses, target.owner)} />
      <ChanceBar
        label="Outcome"
        chances={fatesOf(forecast).map(({ kind, label, percent }) => ({
          name: label,
          percent,
          color: FATE_COLORS[kind],
        }))}
      />
      {#each remarks as remark (remark)}
        <p class="m-0 text-xs text-fg-subtle">{remark}</p>
      {/each}
    </div>
  {:else if attack.refusal !== null}
    <p class="m-0 border-t border-line px-3 py-2.5 text-fg-muted">{refusalText(attack.refusal)}</p>
  {/if}

  {#snippet footer()}
    <Tooltip content={refusal ?? undefined} focusable={refusal !== null} class="grow">
      <Button variant="danger" icon="attack" class="w-full" disabled={refusal !== null} onclick={onAttack}>
        Attack
      </Button>
    </Tooltip>
  {/snippet}
</Panel>
