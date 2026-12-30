<script lang="ts">
  import type { ComponentProps } from "svelte";

  import Icon from "../../../../shared/ui/Icon.svelte";
  import TurnPlanet from "./TurnPlanet.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import { EQUIPMENT, HELD_RESOURCES, type ResourceStock, type StoredResource } from "../../resources";
  import type { GridMeta } from "../../session/protocol";
  import { MARKET_HOTKEY } from "../../state/market";
  import type { NationPeople } from "../../state/people";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import GameToolbarGrid from "./GameToolbarGrid.svelte";
  import GameToolbarResearch from "./GameToolbarResearch.svelte";
  import GameToolbarPeople from "./GameToolbarPeople.svelte";
  import GameToolbarResource from "./GameToolbarResource.svelte";

  type GameToolbarProps = {
    turn: number;
    resources: Record<StoredResource, ResourceStock>;
    /** The electricity, which is no stock. */
    grid: GridMeta;
    people: NationPeople;
    /** The chain the figures open their cards in. Without one, the figures only show. */
    concepts?: ConceptChain;
    /** What a click on the electricity does: open the grid panel, or close it. */
    onGrid?: () => void;
    /** Whether the trading desk is open, and what opens it or closes it. Without one, there is no market. */
    market?: { open: boolean; onToggle: () => void };
    /** What the nation learns, and likewise what opens its screen. Without one, there is no research. */
    research?: ComponentProps<typeof GameToolbarResearch>;
  };
  const { turn, resources, grid, people, concepts, onGrid, market, research }: GameToolbarProps = $props();
</script>

<header>
  <div class="turn">
    <TurnPlanet />
    <div><small>Turn</small><b>{turn}</b></div>
  </div>
  <ul aria-label="People and resources">
    <li class="start"><GameToolbarPeople {people} {concepts} /></li>
    {#each HELD_RESOURCES as resource (resource)}
      <li class:start={resource === "water" || resource === "metals" || resource === EQUIPMENT[0]}>
        {#if resource === "electricity"}
          <GameToolbarGrid {grid} {concepts} onclick={onGrid} />
        {:else}
          <GameToolbarResource {resource} stock={resources[resource]} {concepts} />
        {/if}
      </li>
    {/each}
  </ul>

  {#if research}<GameToolbarResearch {...research} />{/if}
  {#if market}
    <Tooltip
      title="Market"
      content="Buy what you lack and sell what you can spare, for credits."
      hotkey={MARKET_HOTKEY}
    >
      <button type="button" class="market" aria-label="Market" aria-pressed={market.open} onclick={market.onToggle}>
        <Icon name="balance" size="lg" /><span>Market</span>
      </button>
    </Tooltip>
  {/if}
</header>

<style>
  header,
  ul,
  .turn,
  .market {
    display: flex;
    align-items: center;
  }
  header {
    height: var(--spacing-toolbar);
    padding: 8px 12px 0;
    gap: 7px;
    position: relative;
    z-index: 15;
    flex: none;
    color: var(--color-ivory);
    font: 700 21px/1 var(--font-display);
    font-variant-numeric: tabular-nums;
  }
  ul {
    flex: 1;
    min-width: 0;
    height: 100%;
    overflow-x: auto;
    scrollbar-width: thin;
  }
  li {
    flex: 1 0 auto;
    height: 100%;
    background: #102d40f7;
    corner-shape: bevel;
  }
  .start:not(:first-child) {
    margin-left: 7px;
  }
  .start,
  .turn {
    border-top-left-radius: 11px;
  }
  li:has(+ .start),
  li:last-child,
  .turn {
    border-bottom-right-radius: 11px;
  }
  .turn,
  ul,
  .market {
    filter: drop-shadow(0 3px 4px #07172366);
  }
  .turn {
    corner-shape: bevel;
  }
  .turn {
    height: 100%;
    padding: 0 18px 0 12px;
    gap: 11px;
    background:
      radial-gradient(circle at 20% 130%, #346f80, transparent 65%),
      radial-gradient(ellipse at 30% 0%, #355267, transparent 70%), #0d2537;
    border-right: 1px solid #bc9865;
  }
  .turn b {
    display: block;
    font-size: 30px;
  }
  small {
    font: 700 13px/1 var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .turn small {
    color: #ffd185;
    display: block;
  }
  .market {
    cursor: pointer;
    gap: 6px;
    background: var(--color-amber);
    color: var(--color-ink);
    padding: 10px 12px;
    margin: 0;
    font-size: 15px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    clip-path: polygon(8px 0, 100% 0, 100% calc(100% - 8px), calc(100% - 8px) 100%, 0 100%, 0 8px);
  }
  .market[aria-pressed="true"],
  .market:hover,
  .market:focus-visible {
    background: var(--color-ivory);
  }

  @media (width<1480px) {
    .market span {
      display: none;
    }
  }
  @media (width<1200px) {
    .turn {
      gap: 6px;
      padding: 0 8px;
    }
    .market {
      padding: 9px;
    }
  }
  @media (width<1000px) {
    header {
      gap: 0;
      padding: 0;
    }
    ul {
      display: grid;
      grid-template-columns: repeat(5, minmax(max-content, 1fr));
    }
    .turn {
      min-width: 66px;
      flex-direction: column;
      justify-content: center;
      text-align: center;
      border: 0;
    }
    li:nth-child(n + 6) {
      border-top: 1px solid #ffffff25;
    }
    li.start:not(:first-child) {
      margin: 0;
    }
    li:nth-child(3),
    li:nth-child(9) {
      border-left: 4px solid transparent;
      background-clip: padding-box;
    }
    header li,
    header .turn,
    header li.start,
    header li:has(+ .start),
    header li:last-child {
      border-radius: 0;
    }
  }
</style>
