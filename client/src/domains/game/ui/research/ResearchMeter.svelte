<script lang="ts">
  type ResearchMeterProps = {
    /** The points put into a technology so far, and those it takes in all. */
    done: number;
    cost: number;
    /** What the next turn puts into it: nothing while it waits. */
    next?: number;
    /** How thick it is, in CSS pixels. */
    height?: number;
  };
  const { done, cost, next = 0, height = 8 }: ResearchMeterProps = $props();

  const share = $derived(Math.min(100, (100 * done) / cost));
  const coming = $derived(Math.min(100 - share, (100 * next) / cost));
</script>

<!-- How much of a technology is done, then what the next turn adds, hatched. Its figures are written beside it. -->
<span class="meter" style:height="{height}px" aria-hidden="true">
  <i style:width="{share}%"></i>
  {#if coming > 0}<i class="next" style:width="{coming}%"></i>{/if}
</span>

<style>
  .meter {
    display: flex;
    overflow: hidden;
    background: var(--color-surface-sunken);
    border: 1px solid var(--color-line-strong);
    border-radius: 4px 0;
    corner-shape: bevel;
  }
  i {
    background: var(--color-accent);
  }
  .next {
    background: repeating-linear-gradient(115deg, var(--color-accent) 0 2.5px, transparent 2.5px 6px);
    opacity: 0.75;
  }
  @media (prefers-reduced-motion: no-preference) {
    i {
      transition: width 0.35s ease;
    }
  }
</style>
