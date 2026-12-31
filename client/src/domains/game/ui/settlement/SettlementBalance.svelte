<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { buildingDrawing, SETTLEMENT_SPRITES } from "../../../map/entities";
  import { RESOURCE_NAMES, formatChange, type Resource } from "../../resources";
  import type { BalanceRow, SettlementView } from "../../state/settlement";
  import BuildingThumb from "../building/BuildingThumb.svelte";

  const { settlement, tint }: { settlement: SettlementView; tint: number } = $props();
  const { resources, rows, total } = $derived(settlement.balance);
  let selected = $state<Resource | null>(null);
  const focus = $derived(selected && resources.includes(selected) ? selected : null);
  const { contributions, incoming, outgoing } = $derived.by(() => {
    const resource = focus;
    if (!resource) return { contributions: rows, incoming: 0, outgoing: 0 };
    const contributions = rows.filter((row) => row.changes[resource]);
    let incoming = 0;
    let outgoing = 0;
    for (const row of contributions) {
      const change = row.changes[resource] ?? 0;
      if (change > 0) incoming += change;
      else outgoing -= change;
    }
    return { contributions, incoming, outgoing };
  });
</script>

{#snippet amount(resource: Resource, value: number)}
  <span class="amount" title={RESOURCE_NAMES[resource]}>
    <Icon name={resource} label={RESOURCE_NAMES[resource]} size="sm" style="color:var(--color-resource-{resource})" /><b
      class:loss={value < 0}
      class:gain={value > 0}
    >
      {value ? formatChange(value) : "0"}
    </b>
  </span>
{/snippet}
{#snippet source(row: BalanceRow, size: number)}
  {@const building = settlement.ring.find((t) => t.details.building?.id === row.building)?.details.building}
  <BuildingThumb
    sprite={building
      ? (buildingDrawing(building.sprite, building.level)?.sprite ?? null)
      : row.building !== null || row.name === "Its people"
        ? null
        : SETTLEMENT_SPRITES[settlement.stage]}
    icon="population"
    {tint}
    {size}
    ghost={!!row.note}
  />
  <div class="source">
    <b>{row.name}</b>{#if row.at}<small>{row.at.col}, {row.at.row}{row.note ? " · " + row.note : ""}</small>{/if}
  </div>
{/snippet}

<div class="sheet" class:flowing={!!focus}>
  <div class="banner">
    <Icon name="balance" size="lg" /><strong>
      {focus ? RESOURCE_NAMES[focus] : "Settlement balance"}
    </strong><span>Next turn</span>
  </div>
  <div class="tabs" role="group" aria-label="Filter by resource">
    <button aria-pressed={focus === null} onclick={() => (selected = null)}>All</button>
    {#each resources as r (r)}
      <button
        title={RESOURCE_NAMES[r]}
        aria-label={RESOURCE_NAMES[r] + " balance " + formatChange(total[r] ?? 0)}
        aria-pressed={focus === r}
        onclick={() => (selected = focus === r ? null : r)}
      >
        {@render amount(r, total[r] ?? 0)}
      </button>
    {/each}
  </div>
  {#if focus}
    <div class="flow" aria-live="polite">
      <div class="stats">
        <div>In <b>{formatChange(incoming)}</b></div>
        <div>Out <b>{formatChange(-outgoing)}</b></div>
        <div>Net <b>{formatChange(total[focus] ?? 0)}</b></div>
      </div>
      <div class="ratio">
        <i style:width={(100 * incoming) / Math.max(1, incoming + outgoing) + "%"}></i>
      </div>
    </div>
  {/if}
  <div class="label">Source<span>{focus ? "Contribution" : "Change per turn"}</span></div>
  {#each contributions as row (row.building ?? row.name)}
    {@const v = focus ? (row.changes[focus] ?? 0) : 0}

    <div class="entry">
      {@render source(row, 32)}
      {#if focus}
        <div class="bar">
          <i class:negative={v < 0} style:width={(50 * Math.abs(v)) / Math.max(1, incoming, outgoing) + "%"}></i>
        </div>
        <b class="net" class:loss={v < 0} class:gain={v > 0}>{formatChange(v)}</b>
      {:else}
        <div class="changes">
          {#each resources.filter((r) => row.changes[r]) as r (r)}{@render amount(r, row.changes[r] ?? 0)}{:else}<small>
              No change
            </small>{/each}
        </div>
      {/if}
    </div>
  {/each}
  {#if focus}<button class="reset" onclick={() => (selected = null)}>Show all sources</button>{/if}
</div>

<style>
  button {
    color: #fff3d6;
    font: 700 15px var(--font-display);
    padding: 5px 12px;
    cursor: pointer;
  }
  .sheet {
    font: 600 15px/1.2 var(--font-display);
    font-variant-numeric: tabular-nums;
  }
  .banner {
    position: relative;
    padding: 8px 11px;
    background: linear-gradient(112deg, #fff6e1 40%, #f2d394);
    overflow: hidden;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .banner span,
  .label,
  .stats {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    font-weight: 700;
  }
  .banner strong {
    display: block;
    font-size: 18px;
    text-transform: uppercase;
  }
  .banner :global(svg) {
    width: 22px;
    height: 22px;
    color: #946635;
  }
  .tabs {
    display: flex;
    padding: 6px;
    gap: 4px;
    background: #19394d;
    border-bottom: 3px solid #ffca76;
    flex-wrap: wrap;
  }
  .tabs button {
    padding: 4px 0;
    background: #fff6dd;
    color: #142d40;
    border-radius: 7px 0;
    corner-shape: bevel;
    text-align: center;
    font-size: 13px;
    text-transform: uppercase;
    flex: 1 0 46px;
  }
  .amount {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    white-space: nowrap;
    font-size: 16px;
  }
  .tabs .amount {
    display: flex;
    flex-direction: column;
    gap: 1px;
    font-size: 16px;
  }
  .tabs :global(svg) {
    width: 17px;
    height: 17px;
  }
  .gain {
    color: var(--color-success);
  }
  .loss {
    color: var(--color-danger);
  }
  .label {
    display: flex;
    justify-content: space-between;
    color: var(--color-fg-muted);
    padding: 9px 12px 6px;
  }
  .entry {
    display: flex;
    align-items: center;
    padding: 4px 6px;
    gap: 6px;
    margin: 0 7px 4px;
    background: #fff9ea;
    border: 1px solid #d6c9ae;
    border-radius: 9px 0;
    corner-shape: bevel;
    min-height: 45px;
  }
  .source {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .source b {
    display: block;
    font-size: 15px;
    line-height: 16px;
  }
  small {
    font: 400 12px/15px var(--font-sans);
    color: var(--color-fg-muted);
  }
  .changes {
    display: flex;
    gap: 3px;
    justify-content: end;
    flex-wrap: wrap;
    max-width: 51%;
  }
  .changes .amount {
    padding: 3px 4px;
    background: #eee7d3;
    border-radius: 5px 0;
    corner-shape: bevel;
    font-size: 14px;
    gap: 2px;
  }
  .tabs button[aria-pressed="true"] {
    background: #ffca76;
  }
  .tabs button:hover {
    background: #ffe5af;
  }
  .flow {
    background: #19394d;
    padding: 7px 9px;
    margin-bottom: 8px;
    color: #fff4d8;
    margin: 0;
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    text-align: center;
  }
  .stats b {
    display: block;
    font-size: 21px;
    color: #92e3ce;
  }
  .stats div:nth-child(2) b {
    color: #ffad92;
  }
  .stats div:last-child b {
    color: #ffcf80;
  }
  .ratio {
    height: 5px;
    margin-top: 8px;
    background: #ec9478;
  }
  .ratio i {
    display: block;
    height: 100%;
    background: #79dbc6;
  }
  .bar {
    width: 30%;
    height: 8px;
    position: relative;
    background: #e8dfc9;
  }
  .bar:before {
    content: "";
    position: absolute;
    left: 50%;
    height: 14px;
    top: -4px;
    border-left: 1px solid #a69b83;
  }
  .bar i {
    position: absolute;
    height: 100%;
    left: 50%;
    background: #207f73;
  }
  .bar i.negative {
    right: 50%;
    left: auto;
    background: #cc6240;
  }
  .net {
    text-align: right;
    font-size: 18px;
    min-width: 32px;
  }
  .banner span {
    margin-left: auto;
  }
  .reset {
    display: block;
    color: #126275;
    margin: 4px auto;
    font-size: 14px;
  }
  .reset:hover {
    background: #f4dfb6;
  }
  .flowing .banner {
    background: #17384b;
    color: #fff5da;
  }
  .flowing .banner :global(svg),
  .flowing .banner span {
    color: #ffce86;
  }
  .flowing .tabs {
    background: #17384b;
    padding-top: 0;
  }
  .flowing .entry {
    margin: 0;
    border: none;
    border-bottom: 1px solid #d9cdb5;
    border-radius: 0;
    padding: 6px 11px;
    background: transparent;
  }
  .flowing .entry:nth-child(even) {
    background: #fff9eb;
  }
  .changes .amount:has(.gain) {
    background: #d7eadd;
  }
  .changes .amount:has(.loss) {
    background: #f6dfc7;
  }
  .tabs button:first-child {
    flex: 0 0 38px;
  }
</style>
