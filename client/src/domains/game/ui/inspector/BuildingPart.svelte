<script lang="ts">
  import Badge from "../../../../shared/ui/Badge.svelte";
  import { constructionProgress } from "../../../map/constructions";
  import { SETTLEMENT_SPRITES, SETTLEMENT_STAGE_NAMES, buildingDrawing } from "../../../map/entities";
  import { formatChange, formatQuantity } from "../../resources";

  import type { SlotFigures, SlotView, TileDetails } from "../../state/tileDetails";
  import Amounts from "../building/Amounts.svelte";
  import { buildingStatus, cutOffText } from "../building/buildingStatus";
  import BuildingThumb from "../building/BuildingThumb.svelte";
  import type { Choice } from "../building/choices";
  import ConfirmButton from "../building/ConfirmButton.svelte";
  import GridEffectText from "../building/GridEffectText.svelte";
  import OrderButton from "../building/OrderButton.svelte";
  import { doesText } from "../building/outpostText";
  import PeopleCount from "../building/PeopleCount.svelte";
  import Pips from "../building/Pips.svelte";
  import { type PreviewSupply, previewsSupply } from "../building/supplyPreview";
  import WorksRing from "../building/WorksRing.svelte";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import BuildingChoices from "./BuildingChoices.svelte";

  type BuildingPartProps = {
    details: TileDetails;
    slot: SlotView;
    figures: SlotFigures;
    /** What the slot can take, already in the order to offer them. */
    choices: readonly Choice[];
    /** Whether the choices are laid out in the tray above the bar, there being too many for it. */
    inTray: boolean;
    tint: number;
    chain?: ConceptChain;
    unavailable: string | null;
    onChoose: (choice: Choice) => void;
    onUpgrade?: () => void;
    onSwitch?: (on: boolean) => void;
    onDemolish?: () => void;
    onPreview?: PreviewSupply;
  };
  const {
    details,
    slot,
    figures,
    choices,
    inTray,
    tint,
    chain,
    unavailable,
    onChoose,
    onUpgrade,
    onSwitch,
    onDemolish,
    onPreview,
  }: BuildingPartProps = $props();

  const building = $derived(
    slot.state === "built" || slot.state === "construction"
      ? slot.building
      : slot.state === "foreign"
        ? slot.building
        : null,
  );
  const sprite = $derived(building && (buildingDrawing(building.sprite, building.level)?.sprite ?? null));
  const status = $derived(slot.state === "built" ? buildingStatus(slot.building, figures) : null);
  const only = $derived(choices.length === 1 ? choices[0] : null);
  /** What it does besides making and taking, now and at its next level. */
  const does = $derived(doesText(figures));
  const nextDoes = $derived(figures.upgrade ? doesText(figures.upgrade) : null);
  const onlyDoes = $derived(only ? doesText(only) : null);
  /** Whether what goes with an outpost next to the tile is among the choices. */
  const goesWithOne = $derived(
    slot.state !== "free" &&
      choices.some(({ order, outpost, refusal }) => order !== "district" && !outpost && !refusal),
  );
</script>

{#snippet title(text: string)}
  <b class="font-display text-[15px] leading-5 font-semibold tracking-wider whitespace-nowrap text-fg uppercase">
    {text}
  </b>
{/snippet}

<!-- works under way: how long they still take, and the turn they end with -->
{#snippet works(name: string, badge: string, turnsLeft: number, turnsTotal: number)}
  <WorksRing {turnsLeft} {turnsTotal} width={40} />
  <div class="flex min-w-48 flex-col gap-0.5">
    <div class="flex items-center gap-2">{@render title(name)}<Badge tone="accent" size="sm">{badge}</Badge></div>
    <div class="text-xs text-fg-subtle tabular-nums">
      {turnsLeft} of {turnsTotal} turns left{figures.endsTurn ? ` · ends turn ${figures.endsTurn}` : ""}
    </div>
    {@render progress(turnsLeft, turnsTotal)}
  </div>
{/snippet}

<!-- asked of one building, never of the next one inspected -->
{#snippet demolish(building: number)}
  {#if onDemolish}
    {#key building}
      <ConfirmButton
        compact
        label="Demolish"
        icon="demolish"
        warning={figures.stores ? "Nothing is paid back, and what no longer fits is lost" : "Nothing is paid back"}
        {unavailable}
        onConfirm={onDemolish}
      />
    {/key}
  {/if}
{/snippet}

{#snippet progress(turnsLeft: number, turnsTotal: number)}
  <div class="mt-0.5 h-[3px] bg-line">
    <i
      class="block h-full bg-linear-to-r from-[#8ea2ff] to-accent"
      style:width="{100 * constructionProgress({ turnsLeft, turnsTotal })}%"
    ></i>
  </div>
{/snippet}

{#if slot.state === "built" && status}
  <div class="flex min-w-0 flex-1 basis-20 flex-col gap-0.5">
    <div class="flex items-center gap-2">
      <Pips
        count={slot.building.level}
        of={slot.building.levels}
        label="Level {slot.building.level} of {slot.building.levels}"
      />
      {#if status.badge}<Badge tone={status.badge.tone} size="sm">{status.badge.text}</Badge>{/if}
    </div>
    <!-- struck through while it stands idle: what it would, were it running -->
    <div class="flex flex-wrap items-center gap-x-1.5 font-display text-sm leading-[18px] font-semibold text-fg-muted">
      <span class={["inline-flex gap-1.5 empty:hidden", status.idle || status.full ? "idle" : "text-success"]}>
        <Amounts amounts={figures.output} sign={1} />
        {#if (figures.power ?? 0) > 0}<Amounts amounts={{ electricity: figures.power }} sign={1} />{/if}
      </span>
      <span class={["inline-flex gap-1.5 empty:hidden", status.idle ? "idle" : "text-danger"]}>
        <Amounts amounts={status.full ? { credits: figures.upkeep?.credits } : figures.upkeep} sign={-1} />
      </span>
      {#if status.full}
        <span class="idle inline-flex gap-1.5 empty:hidden">
          <Amounts amounts={{ ...figures.upkeep, credits: 0 }} sign={-1} />
        </span>
      {/if}
      {#if (figures.power ?? 0) < 0}
        <span class={["inline-flex", status.drawing ? "text-danger" : "idle"]}>
          <Amounts amounts={{ electricity: -figures.power! }} sign={-1} />
        </span>
      {/if}
      {#if figures.output || figures.upkeep || figures.power}<span>/ turn</span>{/if}
      <span class={["inline-flex empty:hidden", status.idle ? "idle" : "text-success"]}>
        <PeopleCount count={figures.housing} prefix="houses" />
      </span>
    </div>
    <!-- the room it makes is not what is left of it, which is none -->
    {#if does && !status.full}
      <div class={["max-w-72 text-xs leading-4", status.idle ? "idle" : "text-fg-muted"]}>{does}</div>
    {/if}
    {#if status.note}
      <p class={["m-0 max-w-72 text-xs leading-4", status.note.alarming ? "text-danger" : "text-fg-subtle"]}>
        {status.note.text}
      </p>
    {:else if status.upgrading}
      <div class="text-xs text-fg-subtle tabular-nums">
        Level {slot.building.level + 1} under way · {slot.building.turnsLeft} of {slot.building.turnsTotal} turns left
      </div>
      {@render progress(slot.building.turnsLeft, slot.building.turnsTotal)}
    {/if}
  </div>
  <div class="flex max-w-full flex-wrap items-start gap-[7px] self-center [&>div]:gap-0.5">
    {#if figures.upgrade && !status.upgrading}
      <div class="flex flex-col items-start gap-1" {@attach previewsSupply(figures.upgrade.outpost?.supply, onPreview)}>
        <OrderButton
          layout="stacked"
          label="Upgrade"
          icon="upgrade"
          variant="primary"
          cost={figures.upgrade.cost}
          lock={figures.upgrade.lock}
          lacking={figures.upgrade.lacking}
          turns={figures.upgrade.turns}
          {unavailable}
          onclick={onUpgrade}
        />
        {#if nextDoes}<span class="text-xs leading-4 text-fg-muted">{nextDoes}</span>{/if}
        <GridEffectText effect={figures.upgrade.grid} when="once finished" />
      </div>
    {/if}
    {#if onSwitch}
      <div class="flex flex-col items-start gap-1">
        <OrderButton
          label={status.off ? "Switch on" : "Switch off"}
          variant="ghost"
          layout="icon"
          icon="switch"
          {unavailable}
          onclick={() => onSwitch(status.off)}
        />
        <GridEffectText effect={figures.switched} />
      </div>
    {/if}
    {@render demolish(slot.building.id)}
  </div>
{:else if slot.state === "construction"}
  {@render works(slot.building.name, "Level 1 under way", slot.turnsLeft, slot.turnsTotal)}
  {#if slot.building.cutOff}
    <p class="m-0 max-w-64 text-xs leading-4 text-danger">{cutOffText(slot.building, true)}</p>
  {/if}
  <div class="self-center">{@render demolish(slot.building.id)}</div>
{:else if slot.state === "laying"}
  {@render works("District", "Being laid out", slot.turnsLeft, slot.turnsTotal)}
{:else if slot.state === "free" || slot.state === "land" || slot.state === "open"}
  {#if only}
    <BuildingThumb sprite={null} {tint} />
    <div class="flex min-w-0 flex-col gap-0.5">
      <div class="flex items-center gap-2">
        {@render title(slot.state === "land" ? "No district" : "Nothing built")}
        {#if only.favoured}<Badge tone="success" size="sm">{only.favoured}</Badge>{/if}
      </div>
      <p class="m-0 max-w-64 text-xs leading-4 text-fg-muted">
        {#if only.order === "district"}
          A district makes room for a building here{only.housing
            ? `, and houses ${formatQuantity(only.housing)} people`
            : ""}.
        {:else}
          {#if onlyDoes}{onlyDoes}.{/if}
          <span class="inline-flex flex-wrap items-center gap-x-1.5">
            {only.name}:
            <span class="inline-flex gap-1.5 text-success"><Amounts amounts={only.output} sign={1} /></span>
            <span class="inline-flex gap-1.5 text-danger"><Amounts amounts={only.upkeep} sign={-1} /></span>
            / turn
            <span class="inline-flex text-success empty:hidden">
              <PeopleCount count={only.housing} prefix="houses" />
            </span>
          </span>
        {/if}
      </p>
    </div>
    <div class="flex flex-col items-start gap-1 self-center" {@attach previewsSupply(only.outpost?.supply, onPreview)}>
      <OrderButton
        label={only.order === "district" ? "Lay out a district" : `Build ${only.name.toLowerCase()}`}
        icon="plus"
        variant="primary"
        cost={only.cost}
        lock={only.lock}
        lacking={only.lacking}
        turns={only.turns}
        {unavailable}
        onclick={() => onChoose(only)}
      />
      <GridEffectText effect={only.grid} when="once built" />
    </div>
  {:else if inTray || choices.length === 0}
    <BuildingThumb sprite={null} {tint} />
    <div class="flex min-w-0 flex-col gap-0.5">
      <div class="flex items-center gap-2">
        {@render title(details.district ? "Free district" : slot.state === "open" ? "Open ground" : "Nothing built")}
        <Badge tone="accent" size="sm">Buildable</Badge>
      </div>
      <p class="m-0 max-w-80 text-xs leading-4 text-fg-muted">
        {#if choices.length === 0}
          Nothing the nation can build suits this tile.
        {:else if slot.state === "free"}
          One building fits here: pick it above.
        {:else}
          {slot.state === "land" ? "A district fits here, or an" : "An"}
          <ConceptTerm id="outpost" text="outpost" {chain} />{slot.state === "land" ? "" : " fits here"}{goesWithOne
            ? ", or what goes with the one next to it"
            : ""}: pick it above.
        {/if}
      </p>
    </div>
  {:else}
    <span
      class="rotate-180 font-display text-[11px] font-semibold tracking-[.08em] text-fg-subtle uppercase [writing-mode:vertical-rl]"
    >
      Build
    </span>
    <BuildingChoices {choices} {tint} {unavailable} {onChoose} {onPreview} />
  {/if}
{:else if slot.state === "foreign" && slot.building}
  <BuildingThumb {sprite} tint={slot.owner.color} />
  <div class="flex min-w-0 flex-col gap-0.5">
    <div class="flex items-center gap-2">
      {#if slot.building.level > 0}
        <Pips
          count={slot.building.level}
          of={slot.building.levels}
          label="Level {slot.building.level} of {slot.building.levels}"
        />
      {/if}
    </div>
    <div class="text-xs text-fg-muted">
      {slot.building.level === 0 ? "Being built by" : "Belongs to"}
      {slot.owner.name}
    </div>
  </div>
{:else if slot.state === "settlement"}
  <BuildingThumb sprite={SETTLEMENT_SPRITES[slot.settlement.stage]} tint={details.owner?.color ?? tint} zoom={0.92} />
  <div class="flex min-w-0 flex-col gap-0.5">
    <div class="flex items-center gap-2">
      {@render title(slot.settlement.name)}
      <Badge tone="accent" size="sm">{SETTLEMENT_STAGE_NAMES[slot.settlement.stage]}</Badge>
      {#if slot.settlement.capital}<Badge size="sm">Capital</Badge>{/if}
      {#if figures.holding?.dark}<Badge tone="danger" size="sm">No power</Badge>{/if}
    </div>
    {#if figures.holding}
      <div class="flex items-center gap-1.5 text-xs text-fg-muted">
        This <ConceptTerm id="settlement" text="settlement" {chain} /> has
        <span class="font-display text-sm font-semibold text-fg tabular-nums">
          {formatQuantity(figures.holding.people.count)}
        </span>
        people,
        <span
          class={[
            "font-display text-sm font-semibold tabular-nums",
            figures.holding.people.change < 0 ? "text-danger" : figures.holding.people.change > 0 && "text-success",
          ]}
        >
          {formatChange(figures.holding.people.change)}
        </span>
        next turn
      </div>
      {#if figures.holding.dark}
        <p class="m-0 max-w-72 text-xs leading-4 text-danger">
          Without electricity its works wait, and nobody more comes.
        </p>
      {/if}
    {:else if details.owner}
      <div class="text-xs text-fg-muted">Belongs to {details.owner.name}</div>
    {/if}
  </div>
{:else if slot.state === "none"}
  <!-- why the player's own ground takes nothing; water and what is nobody's go without saying -->
  <p class="m-0 max-w-80 text-[13px] leading-[18px] text-fg-muted">
    {slot.reason}
  </p>
{/if}

<style>
  .idle {
    color: var(--color-fg-subtle);
    text-decoration: line-through;
  }
</style>
