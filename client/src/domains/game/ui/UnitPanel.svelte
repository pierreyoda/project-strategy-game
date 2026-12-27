<script lang="ts" module>
  import Badge from "../../../shared/ui/Badge.svelte";
  import Button from "../../../shared/ui/Button.svelte";
  import Icon from "../../../shared/ui/Icon.svelte";
  import Panel from "../../../shared/ui/Panel.svelte";
  import { type CompanyState, companyStates, describeStrength, unitTypeName } from "../../map/entities";
  import { nationColor } from "../nations";
  import type { SelectedUnit } from "../state/activeGame.svelte";
  import { amountTexts } from "../state/stocks";
  import Amounts from "./building/Amounts.svelte";
  import ConfirmButton from "./building/ConfirmButton.svelte";
  import type { ConceptChain } from "./concepts/chain.svelte";
  import ConceptTerm from "./concepts/ConceptTerm.svelte";
  import UnitPortrait from "./UnitPortrait.svelte";
  import { unitSupplyText } from "./unitSupplyText";

  /**
   * A company's circle, like the counter's on the map, on a dark disc: a lit core in a soft glow, a
   * ring in the warning colour, or a faint socket.
   */
  const COMPANY_CLASSES: Record<CompanyState, string> = {
    active: "after:bg-white shadow-[0_0_6px_1px_rgb(191_233_255/0.6)]",
    suppressed: "after:border-[2.5px] after:border-warning",
    lost: "after:bg-white/10",
  };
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
    onDisband: () => void;
  };
  const { selected, viewer, hasNext, chain, unavailable = null, onSkip, onNext, onDisband }: UnitPanelProps = $props();

  const unit = $derived(selected.unit);
  const companies = $derived(companyStates(unit.strength));
  const strength = $derived(describeStrength(unit.strength));
  const spent = $derived(unit.movementLeft === 0);
  const supply = $derived(unitSupplyText(selected.supply, selected.pay));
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
    {:else if spent}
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
    <dd class="flex max-w-36 flex-wrap justify-end gap-1" title={strength} aria-label={strength}>
      {#each companies as state, company (company)}
        <span
          class={[
            "relative size-3.5 rounded-full border border-line-strong bg-ground",
            "after:absolute after:inset-[2px] after:rounded-full after:content-['']",
            COMPANY_CLASSES[state],
          ]}
        ></span>
      {/each}
    </dd>
    <dt class="flex items-center gap-2 text-fg-muted"><Icon name="movement" />Movement</dt>
    <dd class={["text-right font-display font-semibold tabular-nums", spent && "text-fg-subtle"]}>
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
