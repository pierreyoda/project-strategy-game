<script lang="ts">
  import { SETTLEMENT_STAGE_NAMES } from "../../../map/entities";
  import { formatQuantity } from "../../resources";
  import type { Inhabited } from "../../state/people";
  import GridEffectText from "../building/GridEffectText.svelte";
  import OrderButton from "../building/OrderButton.svelte";
  import WorksBar from "../building/WorksBar.svelte";
  import { capText } from "./settlementText";

  type SettlementUpgradeProps = {
    settlement: Inhabited;
    compact?: boolean;
    compare?: boolean;
    /** Why no order can be given, as the button's tooltip; `null` lets it be. */
    unavailable?: string | null;
    onRaise: () => void;
  };
  const { settlement, compact = false, compare = true, unavailable = null, onRaise }: SettlementUpgradeProps = $props();

  const { people, level, raise } = $derived(settlement);
  const nameOf = (stage: typeof level.stage) => SETTLEMENT_STAGE_NAMES[stage].toLowerCase();

  /** What the level gives and takes, now and once raised. */
  const lines = $derived(
    raise
      ? [
          { name: "Houses", now: formatQuantity(level.housing), next: formatQuantity(raise.next.housing) },
          { name: "Districts, by its people", now: capText(level.districts), next: capText(raise.next.districts) },
          {
            name: "Draws electricity",
            now: formatQuantity(level.electricity),
            next: formatQuantity(raise.next.electricity),
          },
          // said where it changes, a foothold being the only one that raises none
          ...((level.recruitsAbove === null) === (raise.next.recruitsAbove === null)
            ? []
            : [
                {
                  name: "Raises divisions",
                  now: level.recruitsAbove === null ? "No" : "Yes",
                  next: raise.next.recruitsAbove === null ? "No" : "Yes",
                },
              ]),
        ]
      : [],
  );
</script>

<!-- What a settlement can be raised to next, what that changes, and the order: or how far its works have come. -->
{#if raise}
  <section class:compact class="flex flex-col gap-2.5" aria-label="Next level">
    {#if compare}<table>
        <thead>
          <tr>
            <td></td>
            <th scope="col">{SETTLEMENT_STAGE_NAMES[level.stage]}</th>
            <th scope="col">{SETTLEMENT_STAGE_NAMES[raise.next.stage]}</th>
          </tr>
        </thead>
        <tbody>
          {#each lines as { name, now, next } (name)}
            <tr>
              <th scope="row">{name}</th>
              <td>{now}</td>
              <td class="text-fg">{next}</td>
            </tr>
          {/each}
        </tbody>
      </table>{/if}
    {#if raise.works}
      <WorksBar {...raise.works} />
    {:else}
      {#if raise.missing > 0}
        <div class="flex flex-col gap-1.5">
          <p class="m-0 text-[13px] leading-[18px] text-fg-muted tabular-nums">
            A {nameOf(raise.next.stage)} takes {formatQuantity(raise.next.people)} people:
            {formatQuantity(raise.missing)} more.
          </p>
          <div class="h-1.5 bg-line">
            <i class="block h-full bg-fg-subtle" style:width="{(100 * people.count) / raise.next.people}%"></i>
          </div>
        </div>
      {/if}
      <div class="flex flex-col gap-1.5">
        <OrderButton
          class="cost-order"
          label="Raise to a {nameOf(raise.next.stage)}"
          icon="upgrade"
          variant="primary"
          wide
          cost={raise.next.cost}
          lacking={raise.lacking}
          turns={raise.next.turns}
          unavailable={unavailable ??
            (raise.missing > 0 ? `It takes ${formatQuantity(raise.missing)} more people` : null)}
          onclick={onRaise}
        />
        <GridEffectText effect={raise.grid} when="once finished" />
      </div>
    {/if}
  </section>
{:else}
  <p class="m-0 text-[13px] leading-[18px] text-fg-muted">
    A {nameOf(level.stage)} is as far as a settlement goes.
  </p>
{/if}

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    padding: 3px 0 3px 16px;
    font: 600 15px/20px var(--font-display);
    text-align: right;
    color: var(--color-fg-muted);
  }
  td.text-fg {
    color: var(--color-fg);
  }
  thead th {
    font: 600 11px/16px var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--color-fg-subtle);
  }
  tbody th {
    padding-left: 0;
    font: 400 14px/20px var(--font-sans);
    text-align: left;
  }

  .compact {
    gap: 5px;
  }
  .compact table {
    border-collapse: separate;
    border-spacing: 0;
    border-radius: 8px 0;
    overflow: hidden;
    corner-shape: bevel;
  }
  .compact :is(td, th) {
    padding: 1px 7px;
    font-size: 13px;
  }
  .compact thead :is(th, td) {
    background: #1b3c50;
    color: #fff4d8;
    font: 700 12px/22px var(--font-display);
  }
  .compact tr > :last-child {
    background: #f6e3ba;
    color: #173448;
    font-weight: 700;
  }
  .compact thead th:last-child {
    background: #ffca76;
  }
  .compact tbody tr:nth-child(even) {
    background: #efe5cc;
  }
  .compact .bg-line {
    border-radius: 4px 0;
    overflow: hidden;
  }
  .compact .bg-line i {
    background: #c78d36;
  }
</style>
