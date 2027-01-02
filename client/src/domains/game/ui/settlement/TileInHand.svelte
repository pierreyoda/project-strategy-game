<script lang="ts" module>
  import type { Snippet } from "svelte";

  import Badge from "../../../../shared/ui/Badge.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import {
    type EntitySprite,
    SETTLEMENT_SPRITES,
    SETTLEMENT_STAGE_NAMES,
    buildingDrawing,
  } from "../../../map/entities";
  import { formatChange, formatQuantity } from "../../resources";
  import type { ResourceAmounts } from "../../session/protocol";
  import { isDisabled } from "../../state/buildings";
  import type { TileBuilding, TileView } from "../../state/tileDetails";
  import Amounts from "../building/Amounts.svelte";
  import { buildingStatus, cutOffText } from "../building/buildingStatus";
  import BuildingThumb from "../building/BuildingThumb.svelte";
  import Changes from "../building/Changes.svelte";
  import { type Choice, choiceKey, choicesOf } from "../building/choices";
  import ConfirmButton from "../building/ConfirmButton.svelte";
  import GridEffectText from "../building/GridEffectText.svelte";
  import OrderButton from "../building/OrderButton.svelte";
  import { doesText } from "../building/outpostText";
  import PeopleCount from "../building/PeopleCount.svelte";
  import Pips from "../building/Pips.svelte";
  import { type PreviewSupply, previewsSupply } from "../building/supplyPreview";
  import WorksBar from "../building/WorksBar.svelte";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import { depositText, ownershipText } from "../tile/tileText";
  import { depositName } from "./settlementText";
  import SettlementUpgrade from "./SettlementUpgrade.svelte";

  /** What a building does each turn at a level. */
  type Rate = { output?: ResourceAmounts; upkeep?: ResourceAmounts; power?: number };

  /** A building's lines, now and at its next level: what it makes, uses and draws, none for what is neither. */
  const ratesOf = (now: Rate, next: Rate | undefined) => {
    const made = ({ output, power = 0 }: Rate): ResourceAmounts =>
      power > 0 ? { ...output, electricity: power } : { ...output };
    const drawn = ({ power = 0 }: Rate): ResourceAmounts => (power < 0 ? { electricity: -power } : {});
    const lines: {
      name: "Makes" | "Uses" | "Draws";
      sign: 1 | -1;
      now: ResourceAmounts;
      next: ResourceAmounts | undefined;
    }[] = [
      { name: "Makes", sign: 1, now: made(now), next: next && made(next) },
      { name: "Uses", sign: -1, now: { ...now.upkeep }, next: next && { ...next.upkeep } },
      { name: "Draws", sign: -1, now: drawn(now), next: next && drawn(next) },
    ];
    return lines.filter((line) => Object.keys({ ...line.now, ...line.next }).length > 0);
  };

  const spriteOf = (building: TileBuilding): EntitySprite | null =>
    buildingDrawing(building.sprite, building.level)?.sprite ?? null;
</script>

<script lang="ts">
  type TileInHandProps = {
    tile: TileView;
    /** The nation being played. */
    viewer: number;
    /** The colour of the viewer's nation, for the marks of its buildings. */
    tint: number;
    chain?: ConceptChain;
    /** Why no order can be given, as the buttons' tooltip; `null` lets them be. */
    unavailable?: string | null;
    onBuild: (template: string) => void;
    onDistrict: () => void;
    onUpgrade: () => void;
    onSwitch: (on: boolean) => void;
    onDemolish: () => void;
    /** Raise the settlement to its next level, its own tile being in hand. */
    onRaise: () => void;
    /** Show on the map how far a node would carry supply, before it is ordered. */
    onPreview?: PreviewSupply;
  };
  const {
    tile,
    viewer,
    tint,
    chain,
    unavailable = null,
    onBuild,
    onDistrict,
    onUpgrade,
    onSwitch,
    onDemolish,
    onRaise,
    onPreview,
  }: TileInHandProps = $props();

  const { details, slot, figures } = $derived(tile);
  const place = $derived(`${details.coords.col}, ${details.coords.row}`);
  const at = $derived(`tile ${place}`);
  /** What the building stands on, or what it is out of the settlement's districts, before where. */
  const ground = $derived.by(() => {
    const { building } = details;
    if (building?.outpost) {
      return `Outpost · ${at}`;
    }
    if (building?.beside) {
      return `Goes with the ${building.beside.toLowerCase()} · ${at}`;
    }
    return `${details.district || !details.deposit ? "District" : depositName(details)} · ${at}`;
  });

  const choose = ({ order }: Choice) => (order === "district" ? onDistrict() : onBuild(order.template));
  /** What an outpost takes from the settlement, two tiles away from it. */
  const TAKES_ROOM = "An outpost belongs to no settlement, and no district can be laid out where one stands.";
</script>

{#snippet title(text: string)}
  <b class="font-display text-base leading-5 font-semibold tracking-wider text-fg uppercase">{text}</b>
{/snippet}

{#snippet head(
  name: string,
  under: string,
  art: {
    sprite: EntitySprite | null;
    icon?: IconName;
    tint?: number;
    ghost?: boolean;
    disabled?: boolean;
    zoom?: number;
  },
  badge?: { text: string; tone: "neutral" | "accent" | "success" | "warning" | "danger" } | null,
  building?: TileBuilding,
)}
  <header class="flex">
    <BuildingThumb tint={art.tint ?? tint} size={60} {...art} />
    <div class="flex min-w-0 grow flex-col gap-0.5">
      <div class="flex flex-wrap items-center gap-x-2">
        {@render title(name)}
        {#if building && building.level > 0}
          <Pips count={building.level} of={building.levels} label="Level {building.level} of {building.levels}" />
        {/if}
      </div>
      <div class="text-xs text-fg-subtle tabular-nums">{under}</div>
    </div>
    {#if badge}<Badge tone={badge.tone} size="sm">{badge.text}</Badge>{/if}
  </header>
{/snippet}

<!-- one fact, its name on the left -->
{#snippet row(name: string | Snippet, value: Snippet)}
  <div class="fact flex items-center justify-between gap-3">
    <span class="flex items-center gap-2 text-fg-muted">
      {#if typeof name === "string"}{name}{:else}{@render name()}{/if}
    </span>
    <span class="figures justify-end text-right">{@render value()}</span>
  </div>
{/snippet}

{#snippet deposit()}
  {#if details.deposit}
    {@const { resource } = details.deposit}
    {#snippet name()}
      <Icon name={resource} size="sm" style="color: var(--color-resource-{resource})" />
      <ConceptTerm id="deposit" text="Deposit" {chain} />
    {/snippet}
    {#snippet value()}{details.deposit ? depositText(details.deposit) : ""}{/snippet}
    {@render row(name, value)}
  {/if}
{/snippet}

{#snippet note(text: string, alarming = false)}
  <p class={["m-0 text-[13px] leading-[18px]", alarming ? "text-danger" : "text-fg-muted"]}>{text}</p>
{/snippet}

<!-- asked of one building, never of the next one in hand -->
{#snippet demolish(building: TileBuilding)}
  {#key building.id}
    <ConfirmButton
      label="Demolish"
      icon="demolish"
      warning="Nothing is paid back"
      {unavailable}
      onConfirm={onDemolish}
    />
  {/key}
{/snippet}

<!-- what the tile can take, each with its button -->
{#snippet offers(choices: readonly Choice[])}
  <ul class="m-0 flex list-none flex-col p-0">
    {#each choices as choice (choiceKey(choice))}
      {@const does = doesText(choice)}
      <li class="flex items-center" {@attach previewsSupply(choice.outpost?.supply, onPreview)}>
        <BuildingThumb sprite={choice.sprite} {tint} size={48} ghost={choice.refusal !== undefined} />
        <div class="flex min-w-0 grow flex-col">
          <div class="flex flex-wrap items-center gap-x-2">
            {@render title(choice.name)}
            {#if choice.favoured}<Badge tone="success" size="sm">{choice.favoured}</Badge>{/if}
          </div>
          {#if choice.refusal !== undefined}
            <span class="text-xs leading-4 text-fg-muted">Not here: {choice.refusal}</span>
          {:else if choice.order === "district"}
            <span class="flex flex-wrap items-center gap-x-2.5 text-xs text-fg-muted">
              Room for any building <PeopleCount count={choice.housing} prefix="houses" />
            </span>
          {:else}
            {#if does}<span class="text-xs leading-4 text-fg-muted">{does}</span>{/if}
            <span class="figures">
              <span class="contents text-success"><Amounts amounts={choice.output} sign={1} /></span>
              <span class="contents text-success"><PeopleCount count={choice.housing} prefix="houses" /></span>
              <span class="contents text-danger"><Amounts amounts={choice.upkeep} sign={-1} /></span>
              <GridEffectText effect={choice.grid} />
            </span>
          {/if}
          {#if choice.refusal === undefined}
            <span class="figures cost text-[13px]! leading-4!">
              <Amounts amounts={choice.cost} />
              <span class="text-fg-subtle">{choice.turns} {choice.turns === 1 ? "turn" : "turns"}</span>
            </span>
          {/if}
        </div>
        {#if choice.refusal === undefined}
          <OrderButton
            class="build-order"
            label={choice.order === "district" ? "Lay out" : "Build"}
            cost={choice.cost}
            lock={choice.lock}
            lacking={choice.lacking}
            {unavailable}
            onclick={() => choose(choice)}
          />
        {/if}
      </li>
    {:else}
      <li>{@render note("Nothing the nation can build suits this tile.")}</li>
    {/each}
  </ul>
{/snippet}

<!-- The tile in hand, under those of the settlement: what it is, what it comes to, and the orders it takes. -->
<section class="flex min-w-0 flex-col gap-1 text-sm" aria-label="Tile {details.coords.col}, {details.coords.row}">
  {#if slot.state === "built"}
    {@const { building } = slot}
    {@const status = buildingStatus(building, figures)}
    {@const next = figures.upgrade}
    {@const does = doesText(figures)}
    {@const nextDoes = next ? doesText(next) : null}
    {@render head(
      building.name,
      ground,
      { sprite: spriteOf(building), disabled: isDisabled(building) },
      status.badge ?? { text: "Working", tone: "success" },
      building,
    )}
    <table class="rates">
      <thead>
        <tr>
          <td></td>
          <th scope="col">Now</th>
          {#if next}<th scope="col">Level {building.level + 1}</th>{/if}
        </tr>
      </thead>
      <tbody>
        {#each ratesOf(figures, next) as line (line.name)}
          <tr>
            <th scope="row">{line.name}</th>
            <!-- struck through while it does not: what it would, were it running -->
            <td
              class={(line.name === "Draws" ? !status.drawing : status.idle)
                ? "idle"
                : line.sign > 0
                  ? "made"
                  : "taken"}
            >
              <span class="figures"><Amounts amounts={line.now} sign={line.sign} /></span>
            </td>
            {#if next}
              <td class={line.sign > 0 ? "made" : "taken"}>
                <span class="figures"><Amounts amounts={line.next} sign={line.sign} /></span>
              </td>
            {/if}
          </tr>
        {/each}
        {#if figures.housing || next?.housing}
          <tr>
            <th scope="row">Houses</th>
            <td class={status.idle ? "idle" : "made"}>
              <span class="figures"><PeopleCount count={figures.housing} /></span>
            </td>
            {#if next}
              <td class="made"><span class="figures"><PeopleCount count={next.housing} /></span></td>
            {/if}
          </tr>
        {/if}
      </tbody>
    </table>
    {@render deposit()}
    {#if does}
      <p class={["m-0 text-[13px] leading-[18px]", status.idle ? "idle" : "text-fg-muted"]}>{does}</p>
    {/if}
    {#if status.note}{@render note(status.note.text, status.note.alarming)}{/if}
    {#if status.upgrading}
      <WorksBar turnsLeft={building.turnsLeft} turnsTotal={building.turnsTotal} endsTurn={figures.endsTurn} />
    {:else if next}
      <div class="flex flex-col gap-1.5" {@attach previewsSupply(next.outpost?.supply, onPreview)}>
        <OrderButton
          label="Level {building.level + 1}"
          icon="upgrade"
          variant="primary"
          class="cost-order"
          wide
          cost={next.cost}
          lock={next.lock}
          lacking={next.lacking}
          turns={next.turns}
          {unavailable}
          onclick={onUpgrade}
        />
        {#if nextDoes}<span class="text-xs leading-4 text-fg-muted">{nextDoes}</span>{/if}
        <GridEffectText effect={next.grid} when="once finished" />
      </div>
    {/if}
    <div class="actions flex items-center">
      <OrderButton
        label={status.off ? "Switch on" : "Switch off"}
        icon="switch"
        {unavailable}
        onclick={() => onSwitch(status.off)}
      />
      <GridEffectText effect={figures.switched} />
      <span class="grow"></span>
      {@render demolish(building)}
    </div>
  {:else if slot.state === "construction"}
    {@const { building } = slot}
    {@render head(
      building.name,
      ground,
      { sprite: spriteOf(building), ghost: true },
      { text: "Being built", tone: "accent" },
    )}
    <WorksBar turnsLeft={slot.turnsLeft} turnsTotal={slot.turnsTotal} endsTurn={figures.endsTurn} />
    {#if building.cutOff}{@render note(cutOffText(building, true), true)}{/if}
    {#if figures.upgrade}
      {@const { output, upkeep, power, housing } = figures.upgrade}
      {#snippet value()}
        {#each ratesOf({ output, upkeep, power }, undefined) as line (line.name)}
          <span class={["contents", line.sign > 0 ? "text-success" : "text-danger"]}>
            <Amounts amounts={line.now} sign={line.sign} />
          </span>
        {/each}
        <span class="contents text-success"><PeopleCount count={housing} prefix="houses" /></span>
      {/snippet}
      {@render row("Once built, each turn", value)}
    {/if}
    {@render deposit()}
    <div>{@render demolish(building)}</div>
  {:else if slot.state === "laying"}
    {@render head(
      "District",
      `Tile ${place}`,
      { sprite: null, icon: "district" },
      { text: "Being laid out", tone: "accent" },
    )}
    <WorksBar turnsLeft={slot.turnsLeft} turnsTotal={slot.turnsTotal} endsTurn={figures.endsTurn} />
    {@render note("Once laid out, it takes any building that needs no deposit.")}
  {:else if slot.state === "land"}
    {@render head(details.terrainName, `No district yet · ${at}`, { sprite: null, icon: "district" })}
    {@render note(
      `A district is a building slot. Once laid out, it takes any building that needs no deposit. Each one costs more than the last.${
        details.owner ? "" : " This one claims the tile, which is nobody's land yet."
      }`,
    )}
    {#if figures.district}
      {#if figures.district.housing > 0}
        {#snippet housed()}<PeopleCount count={figures.district?.housing} />{/snippet}
        {@render row("Houses", housed)}
      {/if}
      <OrderButton
        class="cost-order"
        label="Lay out district"
        icon="plus"
        variant="primary"
        wide
        cost={figures.district.cost}
        lacking={figures.district.lacking}
        turns={figures.district.turns}
        {unavailable}
        onclick={onDistrict}
      />
    {/if}
    {#if figures.outposts}
      <div class="mt-2 border-t border-line pt-3">{@render title("Or an outpost")}</div>
      {@render note(TAKES_ROOM)}
      {@render offers(choicesOf({ outposts: figures.outposts }))}
    {/if}
  {:else if slot.state === "open"}
    {@render head(details.terrainName, `Room for an outpost · ${at}`, { sprite: null, icon: "outpost" })}
    {@render note(TAKES_ROOM)}
    {@render offers(choicesOf(figures))}
  {:else if slot.state === "free"}
    <header class="flex justify-between">
      {@render title(details.district ? "Free district" : depositName(details))}
      <span class="text-xs text-fg-subtle tabular-nums">Tile {place}</span>
    </header>
    {@render deposit()}
    {@render offers(choicesOf(figures))}
  {:else if slot.state === "settlement"}
    {@const { settlement } = slot}
    {@const holding = figures.holding}
    {@render head(
      settlement.name,
      `${settlement.capital ? "Capital · " : ""}${SETTLEMENT_STAGE_NAMES[settlement.stage]} · ${at}`,
      { sprite: SETTLEMENT_SPRITES[settlement.stage], tint: details.owner?.color, zoom: 0.92 },
      holding?.dark ? { text: "No power", tone: "danger" } : null,
    )}
    <div class="flex flex-col gap-1.5">
      {#snippet terrain()}{details.terrainName}, {formatQuantity(details.elevation)} m{/snippet}
      {@render row("Stands on", terrain)}
      {#if holding}
        {@const { people } = holding}
        {#snippet count()}
          {formatQuantity(people.count)}
          <span class={people.change > 0 ? "text-success" : people.change < 0 ? "text-danger" : "text-fg-subtle"}>
            {formatChange(people.change)}
          </span>
        {/snippet}
        {@render row("People, and next turn", count)}
        {#snippet theirs()}<Changes changes={people.changes} />{/snippet}
        {#if Object.keys(people.changes).length > 0}{@render row("They pay and use, each turn", theirs)}{/if}
        {#snippet own()}<Changes changes={holding.own} />{/snippet}
        {@render row("Itself, each turn", own)}
        {#if holding.nextDistrict?.terms}
          {@const { cost, turns } = holding.nextDistrict.terms}
          {#snippet terms()}
            <Amounts amounts={cost} />
            <span class="text-fg-subtle">{turns} {turns === 1 ? "turn" : "turns"}</span>
          {/snippet}
          {@render row("Its next district", terms)}
        {/if}
      {/if}
    </div>
    {#if holding?.dark}{@render note(
        "Without electricity its works wait, and nobody more comes to live there.",
        true,
      )}{/if}
    {#if holding?.nextDistrict?.refusal}
      {@render note(`No further district: ${holding.nextDistrict.refusal}.`)}
    {:else if holding?.nextDistrict?.terms}
      {@render note("Pick one of the tiles around it to lay it out.")}
    {/if}
    {#if holding}
      <div class="border-t border-line pt-3.5"><SettlementUpgrade settlement={holding} {unavailable} {onRaise} /></div>
    {/if}
  {:else if slot.state === "foreign"}
    {@render head(
      slot.building?.name ?? details.terrainName,
      `Territory of ${slot.owner.name} · ${at}`,
      { sprite: slot.building && spriteOf(slot.building), icon: "territory", tint: slot.owner.color },
      null,
      slot.building ?? undefined,
    )}
    {@render deposit()}
  {:else if slot.state === "none"}
    {@const owned = ownershipText(details, viewer)}
    {@render head(details.terrainName, owned ? `${owned} · ${at}` : `Tile ${place}`, {
      sprite: null,
      icon: details.terrain === null ? "visibility" : "map",
    })}
    {@render deposit()}
    {@render note(slot.reason)}
  {/if}
</section>

<style>
  .figures {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 10px;
    font: 600 15px/20px var(--font-display);
    font-variant-numeric: tabular-nums;
  }

  .rates {
    border-collapse: separate;
    width: 100%;
  }
  .rates th {
    font: 600 11px/16px var(--font-display);
    letter-spacing: 0.08em;
    text-align: right;
    text-transform: uppercase;
  }
  .rates th[scope="row"] {
    text-align: left;
    color: var(--color-fg-muted);
  }
  .rates td .figures {
    justify-content: flex-end;
  }
  .made {
    color: var(--color-success);
  }
  .taken {
    color: var(--color-danger);
  }
  .idle {
    color: var(--color-fg-subtle);
    text-decoration: line-through;
  }
  header {
    margin: 0 -8px 1px;
    padding: 2px 8px 3px 6px;
    align-items: center;
    background: linear-gradient(112deg, #fff9e8, #f4d293);
    border-bottom: 1px solid #d5bd8a;
    gap: 8px;
    --color-fg-subtle: #785733;
  }
  header b {
    font: 700 18px/20px var(--font-display);
    letter-spacing: 0.025em;
  }
  header > :global(div:first-child),
  li > :global(div:first-child) {
    background: radial-gradient(#537d89, #15364a);
    border: 1px solid #163747;
    color: #ffda90;
  }
  header > b {
    padding: 5px 4px;
  }
  table.rates {
    margin: 0;
    background: #fff9eb;
    border: 1px solid #d6c9ae;
    border-spacing: 0;
    overflow: hidden;
    border-radius: 9px 0;
    corner-shape: bevel;
    table-layout: fixed;
  }
  .rates thead {
    background: #19394d;
  }
  .rates thead th {
    color: #fff4db;
    font-size: 12px;
  }
  .rates thead th:nth-child(3) {
    color: #ffce80;
  }
  .rates td,
  .rates th {
    padding: 2px 8px;
    width: auto;
  }
  .rates th[scope="row"] {
    font: 600 14px/19px var(--font-display);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .rates tbody tr + tr > * {
    border-top: 1px solid #e7dcc3;
  }
  .rates tbody td:nth-child(3) {
    background: #f9edcf;
    opacity: 1;
    border-left: 1px solid #e6d5aa;
  }
  .rates .figures {
    font-size: 16px;
    gap: 2px 6px;
  }
  .fact {
    background: #efe5cc;
    padding: 3px 8px;
    font-size: 13px;
    border-radius: 6px 0;
    corner-shape: bevel;
  }
  .actions {
    border-top: 1px solid #d8cbb1;
    padding-top: 6px;
    flex-wrap: wrap;
    gap: 5px;
  }
  section > p {
    padding: 3px 5px;
  }
  section > ul {
    gap: 4px;
  }
  section > ul > li {
    padding: 3px 6px 3px 4px;
    border: 1px solid #d6c9ae;
    background: #fff9eb;
    gap: 7px;
    border-radius: 9px 0;
    corner-shape: bevel;
  }
  li b {
    font: 700 15px/17px var(--font-display);
    letter-spacing: 0.02em;
  }
  li .figures {
    gap: 1px 5px;
  }
  header > :global(div:first-child) {
    zoom: 0.82;
  }
  .rates tbody tr:nth-child(even) {
    background: #f6efdb;
  }
  .cost {
    background: #19394d;
    color: #fff4db;
    padding: 2px 5px;
    margin-top: 2px;
    border-radius: 5px 0;
    corner-shape: bevel;
    --color-fg-subtle: #ffda90;
    --color-resource-credits: #ffcf80;
    --color-resource-metals: #c6e2ea;
    --color-resource-electricity: #ffcb80;
  }
  .cost > span:last-child {
    margin-left: auto;
    font-weight: 700;
  }
  section :global(button.cost-order) {
    padding-inline: 10px;
    font-size: 15px;
  }
  section :global(button.cost-order .grow) {
    gap: 4px;
    flex-wrap: wrap;
  }
  section :global(button.cost-order:enabled .grow > .inline-flex) {
    background: #ffcf80;
    color: #142d40;
    padding: 3px 5px;
    border-radius: 5px 0;
    corner-shape: bevel;
  }
  section :global(button.cost-order .normal-case) {
    white-space: nowrap;
    font-size: 13px;
  }
  section :global(button.cost-order:enabled) {
    background: #18374a;
    color: #fff4db;
  }
  section :global(button.cost-order:enabled:hover) {
    background: #29576a;
  }
  section :global(button.cost-order:enabled .normal-case) {
    color: #ffda90;
  }
  section :global(button.build-order:enabled) {
    background: #ffcb76;
    border-color: #cf913e;
    color: #17384b;
  }
  section :global(button.build-order:enabled:hover) {
    background: #ffe09e;
  }
</style>
