<script lang="ts">
  import EventLines from "./EventLines.svelte";
  import type { EventLine } from "./eventText";

  type EventLinesProps = { lines: readonly EventLine[] };
  const { lines }: EventLinesProps = $props();
</script>

<!-- What an event does, a line for each thing: what is left to chance shows both sides, with their odds. -->
<ul>
  {#each lines as line, index (index)}
    {#if "sides" in line}
      {#each line.sides as { percent, lines: drawn }, side (side)}
        <li class="side">
          <b class="odds">{percent}%</b>
          <EventLines lines={drawn} />
        </li>
      {/each}
    {:else}
      <li>
        <b class={line.tone}>{line.figure}</b>
        <span>
          {line.what}
          {#if line.time}<small>{line.time}</small>{/if}
        </span>
      </li>
    {/if}
  {/each}
</ul>

<style>
  ul {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: baseline;
    gap: 8px;
    font: 400 14px/19px var(--font-sans);
  }
  b {
    flex: none;
    min-width: 46px;
    padding: 0 6px;
    border-radius: 6px 0;
    corner-shape: bevel;
    text-align: center;
    font: 700 15px/21px var(--font-display);
    font-variant-numeric: tabular-nums;
  }
  small {
    color: var(--color-fg-muted);
    font-size: 13px;
  }
  .good {
    background: #d7eadd;
    color: var(--color-success);
  }
  .bad {
    background: #f8dfcd;
    color: var(--color-danger);
  }
  .neutral {
    background: #e6dec8;
    color: var(--color-fg-muted);
  }
  /* the odds of a side, then all there is to it */
  .side + .side {
    padding-top: 3px;
    border-top: 1px dashed var(--color-line);
  }
  .odds {
    border: 1px solid var(--color-line-strong);
    line-height: 19px;
  }
</style>
