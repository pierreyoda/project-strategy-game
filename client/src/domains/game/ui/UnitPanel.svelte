<script lang="ts" module>
  import Badge from "../../../shared/ui/Badge.svelte";
  import Button from "../../../shared/ui/Button.svelte";
  import Icon from "../../../shared/ui/Icon.svelte";
  import ProgressBar from "../../../shared/ui/ProgressBar.svelte";
  import { unitTypeName } from "../../map/entities";
  import { nationColor } from "../nations";
  import type { SelectedUnit } from "../state/activeGame.svelte";
  import { amountTexts } from "../state/stocks";
  import Amounts from "./building/Amounts.svelte";
  import ConfirmButton from "./building/ConfirmButton.svelte";
  import CompanyDots from "./CompanyDots.svelte";
  import type { ConceptChain } from "./concepts/chain.svelte";
  import ConceptTerm from "./concepts/ConceptTerm.svelte";
  import { aheadText, bonusTexts } from "./experienceText";
  import ReplaceCompany from "./ReplaceCompany.svelte";
  import TierChevrons from "./TierChevrons.svelte";
  import UnitPortrait from "./UnitPortrait.svelte";
  import { unitSupplyText } from "./unitSupplyText";
</script>

<script lang="ts">
  type UnitPanelProps = {
    selected: SelectedUnit;
    /** The nation being played, whose colour the glyph takes. */
    viewer: number;
    hasNext: boolean;
    chain?: ConceptChain;
    /** Why no order can be given, as the button's tooltip; `null` lets it be. */
    unavailable?: string | null;
    onSkip: () => void;
    onNext: () => void;
    onReplace: () => void;
    onDisband: () => void;
  };
  const {
    selected,
    viewer,
    hasNext,
    chain,
    unavailable = null,
    onSkip,
    onNext,
    onReplace,
    onDisband,
  }: UnitPanelProps = $props();

  const unit = $derived(selected.unit);
  const still = $derived(unit.movementLeft === 0);
  const combat = $derived(unit.attack > 0 ? selected.combat : null);
  const attacksLeft = $derived(unit.hasAttacked || (combat && selected.supply.turns >= combat.noAttack) ? 0 : 1);
  const supply = $derived(unitSupplyText(selected.supply, selected.pay, selected.combat));
  const paid = $derived(Object.values(selected.pay.upkeep).some((amount) => amount > 0));
  const returned = $derived(amountTexts(selected.pay.returned).join(" and "));
  const disbandWarning = $derived(
    `${returned === "" ? "Nothing comes back" : `Only ${returned} come back`}: its people do not return`,
  );
  const strength = $derived(unit.strength);
  const experience = $derived(selected.experience);
  const learned = $derived(experience ? bonusTexts(experience.tier.bonuses).join(", ") : "");
  /** Whether the pointer or the focus is on replacing a company: the bar shows what that takes away. */
  let weighing = $state(false);
  const active = $derived(strength.companies - strength.suppressed - strength.lost);
</script>

<section class="ivory" aria-label="Unit">
  <header class="flex items-center gap-3">
    <div class="status">
      {#if selected.skipped}
        <Badge>Skipped</Badge>
      {:else if unit.hasAttacked}
        <Badge tone="warning">Attacked</Badge>
      {:else if selected.spent}
        <Badge tone="warning">Spent</Badge>
      {:else}
        <Badge tone="accent">Ready</Badge>
      {/if}
    </div>
    <div class="portrait">
      <UnitPortrait type={unit.type} tint={nationColor(viewer)} />
    </div>
    <div class="min-w-0">
      <h2>
        {unitTypeName(unit.type)}
      </h2>
      <div class="font-display text-sm text-signal">Designation {unit.id + 1}</div>
    </div>
  </header>
  <div class="body">
    <dl class="grid text-sm">
      <dt class="strength"><Icon name="health" />Strength</dt>
      <dd class="strength">
        <CompanyDots {strength} />
        <strong>{active} / {strength.companies}</strong>
        <span class="detail">
          {#if strength.lost}{strength.lost} lost{:else if strength.suppressed}{strength.suppressed} suppressed{:else}Full
            strength{/if}
        </span>
      </dd>
      {#if experience}
        <dt class="strength experience"><Icon name="experience" /><ConceptTerm id="experience" {chain} /></dt>
        <dd class="strength experience">
          <span class="tier"><TierChevrons count={experience.tier.chevrons} />{experience.tier.name}</span>
          <ProgressBar
            value={experience.learned}
            max={experience.asked}
            change={weighing && experience.next ? -(experience.dilution?.points ?? 0) : 0}
            tone="amber"
            height={10}
            label="Experience"
            valueText="{experience.tier.name}, {aheadText(experience)}"
          />
          <span class="detail">{aheadText(experience)}</span>
        </dd>
      {/if}
      {#if combat}
        <dt class="flex items-center gap-2 text-fg-muted">
          <Icon name="attack" /><span><ConceptTerm id="attack" {chain} />, defence</span>
        </dt>
        <dd class="text-right font-display font-semibold tabular-nums">{unit.attack}, {unit.defence}</dd>
        <dt class="flex items-center gap-2 text-fg-muted"><Icon name="target" />Attacks left</dt>
        <dd class={["text-right font-display font-semibold tabular-nums", attacksLeft === 0 && "text-fg-subtle"]}>
          {attacksLeft} / 1
        </dd>
        <dt class="flex items-center gap-2 text-fg-muted"><Icon name="defense" />Position</dt>
        <dd class="text-right">
          {#if unit.dugIn}
            <Badge tone="success" size="sm">Dug in</Badge>
          {:else}
            <span class="font-display font-semibold text-fg-muted">Not dug in</span>
          {/if}
        </dd>
      {/if}
      <dt class="flex items-center gap-2 text-fg-muted"><Icon name="movement" />Movement</dt>
      <dd class={["text-right font-display font-semibold tabular-nums", still && "text-fg-subtle"]}>
        {unit.movementLeft} / {unit.movement}
      </dd>
      <dt class="flex items-center gap-2 text-fg-muted"><Icon name="map" />Sight</dt>
      <dd class="text-right font-display font-semibold tabular-nums">{unit.sight}</dd>
      <dt class="flex items-center gap-2 text-fg-muted">
        <Icon name="supply" /><ConceptTerm id="supply" {chain} />
      </dt>
      <dd class="text-right">
        {#if supply.alarming}
          <Badge tone="warning" size="sm">{supply.label}</Badge>
        {:else}
          <span class="font-display font-semibold">{supply.label}</span>
        {/if}
      </dd>
      {#if paid}
        <dt class="flex items-center gap-2 text-fg-muted">
          <Icon name="credits" /><ConceptTerm id="upkeep" {chain} />
        </dt>
        <dd class="upkeep flex-wrap gap-2">
          {#if selected.pay.short}<Badge tone="warning" size="sm">Unpaid</Badge>{/if}
          <span class="inline-flex flex-wrap gap-1.5 font-display font-semibold">
            <Amounts amounts={selected.pay.upkeep} sign={-1} />
            <span class="font-sans font-normal text-fg-subtle">/ turn</span>
          </span>
        </dd>
      {/if}
    </dl>
    {#if learned !== ""}
      <p class="m-0 mt-1.5 text-xs leading-4 text-fg-muted">{experience?.tier.name}: {learned}.</p>
    {/if}
    {#if supply.cost}
      <p class={["m-0 mt-1.5 text-xs leading-4", supply.cost.alarming ? "text-warning" : "text-fg-subtle"]}>
        {supply.cost.text}
      </p>
    {/if}
    {#if selected.replacement}
      <div
        role="group"
        aria-label="Replacement"
        onpointerenter={() => (weighing = true)}
        onpointerleave={() => (weighing = false)}
        onfocusin={() => (weighing = true)}
        onfocusout={() => (weighing = false)}
        {@attach () => () => (weighing = false)}
      >
        <ReplaceCompany replacement={selected.replacement} dilution={experience?.dilution} {unavailable} {onReplace} />
      </div>
    {/if}
  </div>
  <footer>
    <Button variant="ghost" size="sm" disabled={selected.skipped} onclick={onSkip}>Skip</Button>
    {#key unit.id}
      <ConfirmButton label="Disband" icon="demolish" warning={disbandWarning} {unavailable} onConfirm={onDisband} />
    {/key}
    <Button size="sm" class="next" disabled={!hasNext} onclick={onNext}>Next unit</Button>
  </footer>
</section>

<style>
  section {
    width: 462px;
    max-width: 100%;
    container-type: inline-size;
    max-height: calc(100dvh - var(--spacing-toolbar) - 32px);
    overflow: auto;
    scrollbar-width: thin;
    border: 1px solid #142d40;
    border-radius: 14px 0;
    corner-shape: bevel;
    box-shadow: 0 6px 20px #06182877;
    font-variant-numeric: tabular-nums;
  }
  .body {
    padding: 0 15px 9px;
  }
  .status {
    position: absolute;
    inset: 9px auto auto 14px;
    display: flex;
  }
  .status :global(span) {
    background: var(--color-signal);
    color: #102d40;
  }
  header {
    position: relative;
    isolation: isolate;
    overflow: hidden;
    flex-direction: row-reverse;
    justify-content: space-between;

    padding: 32px 27px 8px 16px;
    min-height: 91px;
    background:
      radial-gradient(circle at 81% 58%, #ffe4a8 0 40px, transparent 41px),
      linear-gradient(112deg, #102d40 36%, #458295 80%, #8bc2bc);
    color: var(--color-ivory);
    border-bottom: 3px solid var(--color-amber);
  }
  header::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    background: #163447b5;
    clip-path: polygon(0 100%, 43% 74%, 55% 83%, 70% 45%, 80% 75%, 95% 48%, 100% 57%, 100% 100%);
  }
  .portrait {
    transform: translate(-17px, -10px) scale(1.86);
  }
  h2 {
    font: 700 25px/1.1 var(--font-display);
    letter-spacing: 0.035em;
    text-transform: uppercase;
  }
  header h2 + div {
    color: var(--color-signal);
    font-size: 14px;
  }

  dl {
    margin: 0 -15px;
    grid-template-columns: auto 1fr auto 1fr;
  }
  dt,
  dd {
    display: flex;
    align-items: center;
    min-height: 31px;
    border-bottom: 1px solid #142d401a;
  }
  dt {
    padding-left: 14px;
    font-size: 13px;
    gap: 5px;
  }
  dd {
    justify-content: end;
    font-size: 16px;
    padding-right: 14px;
  }
  dd:nth-child(odd of dd:not(.strength)):not(:last-of-type) {
    border-right: 1px solid var(--color-line);
  }
  dd.strength,
  dd.upkeep,
  dd:last-of-type:nth-child(odd of dd:not(.strength)) {
    grid-column: 2/-1;
  }
  .strength {
    background: #142d40;
    color: var(--color-ivory);
    --color-warning: #ffcb83;
    min-height: 42px;
  }
  dt.strength {
    font: 700 14px var(--font-display);
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--color-signal);
  }
  dd.strength {
    /* the cells are fractions of a pixel wide, which would let a line of the card through between them */
    box-shadow: -1px 0 #142d40;
    justify-content: flex-start;
    padding-left: 14px;
    gap: 10px;
    font: 700 17px var(--font-display);
  }
  .experience {
    min-height: 36px;
    border-bottom: 0;
    box-shadow: 0 -1px #142d40;
    --color-accent: var(--color-signal);
    --color-surface-sunken: #0d2537;
    --color-line-strong: #57818e;
    --color-danger: #ff9979;
  }
  .experience :global(button) {
    text-transform: inherit;
    letter-spacing: inherit;
  }
  dd.experience {
    box-shadow: -1px -1px #142d40;
  }
  dd.experience > :global([role="progressbar"]) {
    flex: 1;
    min-width: 60px;
  }
  .tier {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .tier :global(svg) {
    color: var(--color-amber);
  }
  .detail {
    margin-left: auto;
    color: var(--color-amber);
    font: 600 14px var(--font-display);
  }
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    padding: 7px 12px;
    border-top: 1px solid var(--color-line);
    background: #142d40;
    color: var(--color-ivory);
    --color-fg-muted: #b7d1dc;
    --color-fg: #fff4db;
    --color-surface-raised: #214458;
  }
  footer :global(.next) {
    background: var(--color-amber);
    border-color: var(--color-amber);
    color: #102d40;
    min-width: 120px;
    height: 34px;
  }
  @container (width < 440px) {
    dl {
      grid-template-columns: auto 1fr;
    }
    dd:nth-child(odd of dd:not(.strength)):not(:last-of-type) {
      border: 0;
      border-bottom: 1px solid #142d401a;
    }
    .detail {
      display: none;
    }
    h2 {
      font-size: 18px;
    }
    footer :global(.next) {
      min-width: 0;
    }
  }
</style>
