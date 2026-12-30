<script lang="ts">
  import { formatQuantity } from "../../resources";
  import { type ResearchView, queueOf, turnsTo } from "../../state/research";
  import GainArt from "./GainArt.svelte";
  import { type Templates, gainsOf, turnsText } from "./technologyText";

  type CurrentResearchProps = { research: ResearchView; templates: Templates; tint: number };
  const { research, templates, tint }: CurrentResearchProps = $props();

  const listed = new Intl.ListFormat("en", { type: "conjunction" });

  const current = $derived(queueOf(research).at(0) ?? null);
  const gains = $derived(current ? gainsOf(templates, current) : []);
  const done = $derived(current ? (research.own.progress[current.id] ?? 0) : 0);
  const shareOf = (points: number): number => (current ? Math.min(100, (100 * points) / current.cost) : 0);
  const learned = $derived(research.technologies.every(({ id }) => research.own.known.includes(id)));
</script>

<!-- The project of the moment, and how far it is. -->
<div class={["current", { idle: !current && !learned }]}>
  {#if current}
    {#if gains.length > 0}<GainArt gain={gains[0]} {tint} size={58} />{/if}
    <div class="text">
      <span class="line"><b>{current.name}</b><em>{turnsText(turnsTo(research, current.id))}</em></span>
      <!-- what is done, then what the next turn adds -->
      <span class="meter" aria-hidden="true">
        <i style:width="{shareOf(done)}%"></i>
        <i class="next" style:width="{Math.min(shareOf(research.own.points), 100 - shareOf(done))}%"></i>
      </span>
      <small>
        {formatQuantity(done)} of {formatQuantity(current.cost)} points<span class="brings">
          . Brings {listed.format(gains.map(({ short }) => short))}
        </span>
      </small>
    </div>
  {:else if learned}
    <div class="text"><b>Everything is known</b><small>There is nothing left to research.</small></div>
  {:else}
    <div class="text">
      <b>Nothing is being researched</b>
      <small>{formatQuantity(research.own.points)} points are lost each turn. Pick a technology.</small>
    </div>
  {/if}
</div>

<style>
  .current {
    flex: 0 1 400px;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 4px;
  }
  .line {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 10px;
  }
  b {
    font: 700 19px/1.1 var(--font-display);
  }
  em {
    font: 700 16px/1 var(--font-display);
    color: #ffd185;
    white-space: nowrap;
  }
  .meter {
    height: 8px;
    display: flex;
    overflow: hidden;
    background: #0a1d2b;
    border-radius: 4px 0;
    corner-shape: bevel;
  }
  i {
    background: var(--color-amber);
  }
  .next {
    background: repeating-linear-gradient(115deg, #ffbf69aa 0 4px, #ffbf6933 4px 7px);
  }
  small {
    font-size: 13px;
    line-height: 1.25;
    color: var(--color-fg-muted);
  }
  .idle b {
    color: var(--color-danger);
  }
  @container research (width < 1240px) {
    .current {
      flex-basis: 320px;
    }
    .brings {
      display: none;
    }
  }
</style>
