<script lang="ts" module>
  import Badge from "../../../shared/ui/Badge.svelte";
  import Button from "../../../shared/ui/Button.svelte";
  import Icon from "../../../shared/ui/Icon.svelte";
  import Panel from "../../../shared/ui/Panel.svelte";
  import { unitTypeName } from "../../map/entities";
  import { nationColor } from "../nations";
  import type { SelectedUnit } from "../state/activeGame.svelte";
  import { amountTexts } from "../state/stocks";
  import Amounts from "./building/Amounts.svelte";
  import ConfirmButton from "./building/ConfirmButton.svelte";
  import CompanyDots from "./CompanyDots.svelte";
  import type { ConceptChain } from "./concepts/chain.svelte";
  import ConceptTerm from "./concepts/ConceptTerm.svelte";
  import ReplaceCompany from "./ReplaceCompany.svelte";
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
</script>

<Panel title="Unit" variant="glass" padding="sm" class="w-72">
  {#snippet actions()}
    {#if selected.skipped}
      <Badge>Skipped</Badge>
    {:else if unit.hasAttacked}
      <Badge tone="warning">Attacked</Badge>
    {:else if selected.spent}
      <Badge tone="warning">Spent</Badge>
    {:else}
      <Badge tone="accent">Ready</Badge>
    {/if}
  {/snippet}

  <div class="flex items-center gap-3">
    <UnitPortrait type={unit.type} tint={nationColor(viewer)} />
    <div class="min-w-0">
      <div class="truncate font-display text-base font-semibold tracking-wide uppercase">
        {unitTypeName(unit.type)}
      </div>
      <div class="font-display text-xs text-fg-subtle tabular-nums">Designation {unit.id + 1}</div>
    </div>
  </div>

  <dl class="mt-3 grid grid-cols-[1fr_auto] items-center gap-x-2 gap-y-1.5 text-sm">
    <dt class="flex items-center gap-2 text-fg-muted"><Icon name="health" />Strength</dt>
    <dd><CompanyDots strength={unit.strength} class="ml-auto" /></dd>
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
      <dd class="flex items-center justify-end gap-2">
        {#if selected.pay.short}<Badge tone="warning" size="sm">Unpaid</Badge>{/if}
        <span class="inline-flex gap-1.5 font-display font-semibold">
          <Amounts amounts={selected.pay.upkeep} sign={-1} />
          <span class="font-sans font-normal text-fg-subtle">/ turn</span>
        </span>
      </dd>
    {/if}
  </dl>
  {#if supply.cost}
    <p class={["m-0 mt-1.5 text-xs leading-4", supply.cost.alarming ? "text-warning" : "text-fg-subtle"]}>
      {supply.cost.text}
    </p>
  {/if}
  {#if selected.replacement}
    <ReplaceCompany replacement={selected.replacement} {unavailable} {onReplace} />
  {/if}
  <!-- asked of one unit, never of the next one selected -->
  {#key unit.id}
    <div class="mt-2 -ml-2">
      <ConfirmButton label="Disband" icon="demolish" warning={disbandWarning} {unavailable} onConfirm={onDisband} />
    </div>
  {/key}

  {#snippet footer()}
    <Button variant="ghost" size="sm" disabled={selected.skipped} onclick={onSkip}>Skip</Button>
    <Button size="sm" class="ml-auto" disabled={!hasNext} onclick={onNext}>Next unit</Button>
  {/snippet}
</Panel>
