<script lang="ts" module>
  import { formatChange } from "../../resources";

  /** A figure of a breakdown: what it is of, and what it adds or takes. */
  export type FigureRow = { label: string; change: number };
</script>

<script lang="ts">
  type FigureBreakdownProps = {
    rows: readonly FigureRow[];
    total: FigureRow;
    /** What the total leads to, under it. */
    note?: { label: string; figure: string; warning: boolean } | null;
  };
  const { rows, total, note = null }: FigureBreakdownProps = $props();
</script>

<!-- colored only when there is something to color: a 0 is neither a gain nor a loss -->
{#snippet figure(change: number)}
  <span class="num" class:surplus={change > 0} class:deficit={change < 0}>{formatChange(change)}</span>
{/snippet}

{#each rows as { label, change } (label)}
  <div class="row"><span>{label}</span>{@render figure(change)}</div>
{/each}
<div class="rule"></div>
<div class="row total"><span>{total.label}</span>{@render figure(total.change)}</div>
{#if note}
  <div class="row" class:warning={note.warning}><span>{note.label}</span><span class="num">{note.figure}</span></div>
{/if}

<style lang="postcss">
  @reference "../../../../index.css";

  .rule {
    @apply my-2 h-px bg-line;
  }

  .row {
    @apply flex justify-between gap-4 leading-[22px];
  }

  .num {
    @apply font-display text-[15px] font-semibold text-fg tabular-nums;
  }

  .total {
    @apply font-display font-semibold tracking-wider text-fg uppercase;
  }

  .warning {
    @apply text-warning;
    .num {
      @apply text-warning;
    }
  }

  .surplus {
    @apply text-success;
  }
  .deficit {
    @apply text-danger;
  }
  /* GridPanel shares the figures and supplies its own footer treatment. */
  :global(.concept-card) {
    .row {
      align-items: center;
      padding: 1px 5px;
      line-height: 18px;
    }
    .row:nth-child(even) {
      background: #112e410a;
    }
    .rule {
      margin: 4px 0 0;
      background: none;
    }
    .row .num {
      border-radius: 5px 0;
      corner-shape: bevel;
      min-width: 42px;
      padding: 0 6px;
      text-align: center;
      background: #23445a;
      font-size: 15px;
      color: #fff6e2;
      font-weight: 700;
    }
    .row .surplus {
      background: #11665c;
      color: #edfff8;
    }
    .row .deficit {
      background: #a44432;
      color: #fff7e8;
    }
    .row.total {
      background: #17384b;
      color: #fff4d8;
      padding: 3px 5px;
      --color-fg: #fff3d4;
      --color-success: #90ead3;
      --color-danger: #ffad98;
      border-radius: 6px 0;
      corner-shape: bevel;
    }
    .total .num {
      background: #092637;
      color: #fff4db;
    }
    .total .surplus {
      color: #94f0d7;
    }
    .total .deficit {
      color: #ffb19b;
    }
    .row.warning {
      background: #f8d7a1;
      color: #783715;
      margin-top: 3px;
      --color-warning: #783715;
    }
  }
</style>
