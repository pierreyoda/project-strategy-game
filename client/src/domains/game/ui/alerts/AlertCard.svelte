<script lang="ts" module>
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { AlertFigure } from "../../session/protocol";
  import {
    type AlertPlaceView,
    type AlertRowView,
    type AlertView,
    type OpenPlaces,
    canPutAway,
  } from "../../state/alerts";
  import { clickText, figureText, iconOf } from "./alertText";

  /** How many lines are shown at most, for the card to stay one. */
  const ROWS_SHOWN = 6;

  const detailsOf = ({ at, note }: AlertRowView) => [at && `${at.col}, ${at.row}`, note].filter(Boolean).join(" · ");

  const toneOf = (figure: AlertFigure) => {
    if (figure.type === "amount" || figure.change === 0) {
      return "text-fg";
    }
    return figure.change > 0 ? "text-success" : "text-danger";
  };
</script>

<script lang="ts">
  type AlertCardProps = {
    alert: AlertView;
    /** Where clicks on it lead, the next one first. */
    ahead: readonly AlertPlaceView[];
    open: OpenPlaces;
  };
  const { alert, ahead, open }: AlertCardProps = $props();

  const rows = $derived(alert.rows.slice(0, ROWS_SHOWN));
  const more = $derived(alert.rows.length - rows.length);
  const click = $derived(clickText(ahead, open));
</script>

<!-- What an alert is about, as its script says it, and what can be done with it: the content of its tooltip. -->
<div class="card">
  <div class="heading flex gap-2 font-display font-semibold">
    <Icon
      name={iconOf(alert.icon)}
      class={[
        "shrink-0 self-center",
        { critical: "text-danger", warning: "text-warning", notice: "text-accent" }[alert.level],
      ]}
    />
    <span class="text-[15px] leading-5 tracking-wider uppercase">{alert.title}</span>
    {#if alert.figure}
      <span class="figure ml-auto text-right text-[13px] tracking-wide">{alert.figure}</span>
    {/if}
  </div>
  {#if alert.text}
    <p class="mt-1 mb-0">{alert.text}</p>
  {/if}

  {#if rows.length > 0}
    <ul class="mt-2 mb-0 flex list-none flex-col gap-0.5 border-t border-line p-0 pt-1.5">
      {#each rows as row, index (index)}
        {@const details = detailsOf(row)}
        <li class="flex items-baseline justify-between gap-4">
          <span class="min-w-0">
            <span class="text-fg">{row.name}</span>
            {#if details}<span class="text-xs text-fg-subtle tabular-nums">{details}</span>{/if}
          </span>
          {#if row.figure}
            <b class={["font-display text-[15px] font-semibold whitespace-nowrap tabular-nums", toneOf(row.figure)]}>
              {figureText(row.figure)}
            </b>
          {/if}
        </li>
      {/each}
      {#if more > 0}
        <li class="text-xs text-fg-subtle">and {more} more</li>
      {/if}
    </ul>
  {/if}

  {#if click || canPutAway(alert)}
    <div class="instructions flex flex-col text-xs">
      {#if click}<span>{click}</span>{/if}
      {#if canPutAway(alert)}<span>Right-click to put it away until it gets worse</span>{/if}
    </div>
  {/if}
</div>

<style>
  .card {
    width: 288px;
    max-width: 100%;
    padding: 0 11px 9px;
  }
  .heading {
    margin: 0 -11px 6px;
    padding: 6px 11px;
    background: #15364b;
    color: #fff6df;
    align-items: center;
    border-bottom: 2px solid var(--stripe);
    --color-danger: #ff9e86;
    --color-warning: #ffcc78;
    --color-accent: #89e1d5;
  }
  .figure {
    color: var(--stripe);
    flex-shrink: 0;
    line-height: 1.1;
  }
  li {
    padding: 2px 4px;
    gap: 6px;
  }
  li:nth-child(odd) {
    background: #e8ddc1;
  }
  .instructions {
    gap: 2px;
    background: #1a3b4e;
    margin: 7px -11px -9px;
    padding: 5px 11px;
    color: #fff3d4;
  }
  .instructions span:first-child {
    font-weight: 600;
    color: var(--stripe);
  }
</style>
