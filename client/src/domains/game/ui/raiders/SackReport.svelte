<script lang="ts">
  import { onMount } from "svelte";

  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import type { MapEntity } from "../../../map/entities";
  import { cssColor } from "../../nations";
  import type { SackReport } from "../../state/raiders";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import ConceptTerm from "../concepts/ConceptTerm.svelte";
  import { sackLines } from "./sackText";

  type SackReportProps = {
    report: SackReport;
    turn: number;
    /** What is drawn on the map, for the settlement's picture. */
    entities?: readonly MapEntity[];
    chain?: ConceptChain;
    /** Show the lair they came from on the map. */
    onLair: (tile: number) => void;
    /** Open the settlement. */
    onSettlement: (settlement: number) => void;
    onClose: () => void;
  };
  const { report, turn, entities = [], chain, onLair, onSettlement, onClose }: SackReportProps = $props();

  const portrait = $derived(
    entities.find(({ tile, sprite }) => tile === report.tile && sprite.entitySet === "settlements"),
  );
  const lines = $derived(sackLines(report));

  const id = $props.id();
  let card: HTMLElement;
  // what is under it is out of reach: the keyboard starts from here
  onMount(() => card.focus());
</script>

<!-- What raiders made of a settlement, as the turn starts: what is gone, and where to go from there. -->
<div class="backdrop">
  <div
    bind:this={card}
    tabindex="-1"
    role="dialog"
    aria-labelledby="{id}-title"
    class="ivory card"
    style:--side={cssColor(report.color)}
  >
    <header>
      <svg viewBox="0 0 460 150" preserveAspectRatio="xMidYMax slice" aria-hidden="true">
        <circle cx="336" cy="86" r="52" fill="#ffd79a" opacity="0.85" />
        <circle cx="336" cy="86" r="84" fill="#ffb867" opacity="0.28" />
        <path class="hills" d="M0 96 60 70 118 92 176 58 244 88 300 66 372 94 420 76 460 90V150H0Z" />
        <path d="M0 122 48 108 96 118 150 102 214 120 276 108 350 122 404 110 460 120V150H0Z" fill="#2c1a1c" />
      </svg>
      {#if portrait}
        <div class="art">
          <EntityPortrait sprite={portrait.sprite} tint={portrait.tint} width={118} height={136} />
        </div>
      {/if}
      <button type="button" aria-label="Close" onclick={onClose}><Icon name="close" size="sm" /></button>
    </header>
    <div class="body">
      <small>by <ConceptTerm id="raiders" text={report.by.toLowerCase()} {chain} /> · Turn {turn}</small>
      <h2 id="{id}-title">{report.name} was sacked</h2>
      <dl>
        {#each lines as { name, figure } (name)}
          <dt>{name}</dt>
          <dd>{figure}</dd>
        {/each}
      </dl>
    </div>
    <footer>
      {#if report.lair}
        {@const { tile, name } = report.lair}
        <Button size="sm" variant="ghost" icon="map" onclick={() => onLair(tile)}>See the {name.toLowerCase()}</Button>
      {:else}
        <span>Nobody knows where they came from.</span>
      {/if}
      <Button size="sm" variant="primary" onclick={() => onSettlement(report.settlement)}>Go to {report.name}</Button>
    </footer>
  </div>
</div>

<style>
  .backdrop {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    overflow: auto;
    padding: 16px;
    background: color-mix(in srgb, var(--color-ground) 55%, transparent);
  }
  .card {
    width: 460px;
    max-width: 100%;
    overflow: hidden;
    border: 1px solid #142d40;
    border-radius: 16px 0;
    corner-shape: bevel;
    box-shadow: var(--shadow-overlay);
    outline: none;
  }
  header {
    position: relative;
    height: 150px;
    border-bottom: 3px solid var(--side);
    background: linear-gradient(#3a1d1d, color-mix(in srgb, var(--side) 88%, #2a1414) 62%, #f0a45a);
  }
  header svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .hills {
    fill: color-mix(in srgb, var(--side) 48%, #2a1414);
  }
  .art {
    position: absolute;
    bottom: 2px;
    left: 50%;
    translate: -50% 0;
    filter: brightness(0.82) sepia(0.35) drop-shadow(0 3px 4px #1a0d0daa);
  }
  header button {
    position: absolute;
    top: 8px;
    right: 10px;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    background: none;
    color: #fff4db;
    cursor: pointer;
  }
  header button:hover {
    color: var(--color-amber);
  }
  header button:focus-visible {
    outline: 2px solid var(--color-amber);
  }
  .body {
    padding: 12px 20px 4px;
  }
  small {
    color: var(--color-danger);
    font: 700 13px/16px var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  small :global(button) {
    text-transform: inherit;
  }
  h2 {
    margin: 0 0 8px;
    overflow-wrap: anywhere;
    font: 700 28px/32px var(--font-display);
  }
  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: baseline;
    margin: 0;
  }
  dt,
  dd {
    margin: 0;
    padding: 5px 0;
    border-top: 1px solid #142d401f;
  }
  dt {
    font: 400 15px/20px var(--font-sans);
  }
  dd {
    color: var(--color-danger);
    font: 700 17px/20px var(--font-display);
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 10px 20px 14px;
  }
  footer span {
    color: var(--color-fg-muted);
    font: 400 13px/18px var(--font-sans);
  }
</style>
