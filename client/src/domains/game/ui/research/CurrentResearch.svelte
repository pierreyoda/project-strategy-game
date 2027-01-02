<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import ProgressBar from "../../../../shared/ui/ProgressBar.svelte";
  import { formatQuantity } from "../../resources";
  import { type ResearchView, isLearned, queueOf, turnsTo } from "../../state/research";
  import GainArt from "./GainArt.svelte";
  import { type Templates, gainsOf, pointsText } from "./technologyText";

  type CurrentResearchProps = { research: ResearchView; templates: Templates; tint: number };
  const { research, templates, tint }: CurrentResearchProps = $props();

  const current = $derived(queueOf(research).at(0) ?? null);
  const gain = $derived(current ? gainsOf(templates, current).at(0) : undefined);
  const done = $derived(current ? (research.own.progress[current.id] ?? 0) : 0);
  const turns = $derived(current ? turnsTo(research, current.id) : null);
</script>

<!-- The project of the moment, how far it is and for how long yet: the card it has in the tree, larger. -->
<div class="current ivory">
  {#if current}
    {#if gain}<GainArt {gain} {tint} size={60} />{/if}
    <div class="text">
      <b>{current.name}</b>
      <!-- a meter of its own for each project: it fills as turns go by, and never from one project to the next -->
      {#key current.id}<ProgressBar value={done} max={current.cost} change={research.own.points} height={14} />{/key}
      <span class="figures">
        <strong>{pointsText(done, current.cost)} points</strong>
        {#if research.own.points > 0}<small>+{formatQuantity(research.own.points)} next turn</small>{/if}
      </span>
    </div>
    <div class="turns">
      <strong>{turns === null ? "—" : formatQuantity(turns)}</strong>
      <small>{turns === 1 ? "turn" : "turns"} left</small>
    </div>
  {:else if isLearned(research)}
    <Icon name="check" size="xl" class="text-accent" />
    <div class="text"><b>Everything is known</b><small>There is nothing left to research.</small></div>
  {:else}
    <Icon name="warning" size="xl" class="text-danger" />
    <div class="text">
      <b class="text-danger">Nothing is being researched</b>
      <small>{formatQuantity(research.own.points)} points are lost each turn. Pick a technology.</small>
    </div>
  {/if}
</div>

<style>
  .current {
    flex: 0 1 400px;
    min-width: 0;
    height: 72px;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 12px 0 6px;
    border-radius: 10px 0;
    corner-shape: bevel;
  }
  .current > :global(svg) {
    flex: none;
    margin-left: 8px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
  }
  b {
    font: 700 19px/1 var(--font-display);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .figures {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 10px;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .figures small {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .figures strong {
    font: 700 16px/1 var(--font-display);
  }
  small {
    font-size: 13px;
    line-height: 1.2;
    color: var(--color-fg-muted);
  }
  .turns {
    display: grid;
    justify-items: center;
    padding-left: 12px;
    border-left: 1px solid var(--color-line);
    white-space: nowrap;
  }
  .turns strong {
    font: 700 34px/0.95 var(--font-display);
    color: var(--color-accent);
  }
  @container research (width < 1240px) {
    .current {
      flex-basis: 340px;
    }
    /* said by the points a turn, a little further */
    .figures small {
      display: none;
    }
  }
</style>
