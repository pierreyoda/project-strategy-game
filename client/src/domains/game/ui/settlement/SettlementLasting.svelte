<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { LastingMeta } from "../../session/protocol";
  import { lastingLines } from "../events/eventText";

  type SettlementLastingProps = { lasting: readonly LastingMeta[] };
  const { lasting }: SettlementLastingProps = $props();

  const lines = $derived(lastingLines(lasting));
  const left = (turns: number) => `${turns} ${turns === 1 ? "turn" : "turns"} left`;
</script>

<!-- What events changed of a settlement for a while, and for how long still: in sight whatever page is open. -->
{#if lines.length > 0}
  <ul aria-label="For a while">
    {#each lines as { figure, what, tone, title, turns }, index (index)}
      <li title="{title}: {left(turns)}">
        <b class={tone}>{figure}</b>
        <span class="what">{what}</span>
        <span class="turns"><Icon name="turn" size="sm" label={left(turns)} />{turns}</span>
      </li>
    {/each}
  </ul>
{/if}

<style>
  /* past four of them, they scroll: the pages need the room */
  ul {
    flex: none;
    max-height: 116px;
    margin: 0;
    padding: 4px 12px;
    overflow-y: auto;
    scrollbar-width: thin;
    border-bottom: 1px solid #e2c98e;
    background: #ffedc7;
    color: var(--color-ink);
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 0;
    font: 500 14px/20px var(--font-sans);
  }
  b {
    flex: none;
    min-width: 46px;
    padding: 0 5px;
    border-radius: 6px 0;
    corner-shape: bevel;
    text-align: center;
    font: 700 15px/21px var(--font-display);
    font-variant-numeric: tabular-nums;
  }
  .good {
    background: #d7eadd;
    color: #216e56;
  }
  .bad {
    background: #f8dfcd;
    color: #ae3f26;
  }
  .what {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .turns {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 4px;
    margin-left: auto;
    font: 700 15px/20px var(--font-display);
    font-variant-numeric: tabular-nums;
  }
</style>
