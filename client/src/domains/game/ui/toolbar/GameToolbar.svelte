<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import Tooltip from "../../../../shared/ui/Tooltip.svelte";
  import { EQUIPMENT, RESOURCES, type ResourceStock, type StoredResource } from "../../resources";
  import type { GridMeta } from "../../session/protocol";
  import { MARKET_HOTKEY } from "../../state/market";
  import type { NationPeople } from "../../state/people";
  import type { ConceptChain } from "../concepts/chain.svelte";
  import GameToolbarGrid from "./GameToolbarGrid.svelte";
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
  };
  const { turn, resources, grid, people, concepts, onGrid, market }: GameToolbarProps = $props();
</script>

<header>
  <ul aria-label="People and resources">
    <li class="people"><GameToolbarPeople {people} {concepts} /></li>
    {#each RESOURCES as resource (resource)}
      <li class:apart={resource === EQUIPMENT[0]}>
        {#if resource === "electricity"}
          <GameToolbarGrid {grid} {concepts} onclick={onGrid} />
        {:else}
          <GameToolbarResource {resource} stock={resources[resource]} {concepts} />
        {/if}
      </li>
    {/each}
  </ul>
  <div class="end">
    {#if market}
      <Tooltip
        title="Market"
        content="Buy what you lack and sell what you can spare, for credits."
        hotkey={MARKET_HOTKEY}
      >
        <Button class="market" icon="balance" aria-label="Market" aria-pressed={market.open} onclick={market.onToggle}>
          <span class="max-lg:hidden">Market</span>
        </Button>
      </Tooltip>
    {/if}
    <div class="turn">
      Turn
      <span>{turn}</span>
    </div>
  </div>
</header>

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: var(--spacing-toolbar);
    flex: none;
    padding: 0 17px;
    background: linear-gradient(var(--color-surface-raised), var(--color-surface-sunken));
    border-bottom: 2px solid var(--color-line-strong);
    box-shadow: 0 3px 14px #06182655;
  }
  ul {
    display: flex;
    flex: 1;
    align-items: center;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }
  li {
    flex: 1 0 auto;
    height: 40px;
    border-right: 1px solid #456173;
  }
  .people {
    flex-grow: 1.04;
  }
  li:has(+ .apart) {
    border-right-color: #a4a287;
  }
  .end {
    display: flex;
    align-items: center;
    gap: 18px;
    padding-left: 18px;
  }
  .end :global(.market) {
    color: var(--color-amber);
    background: #23485c;
    border: 0;
  }
  .end :global(.market[aria-pressed="true"]),
  .end :global(.market:hover) {
    color: var(--color-ink);
    background: var(--color-amber);
  }
  .turn {
    display: grid;
    justify-items: center;
    min-width: 57px;
    color: var(--color-amber);
    font: 700 13px/1 var(--font-display);
    letter-spacing: 0.105em;
    text-transform: uppercase;
  }
  .turn span {
    font-size: 26px;
    letter-spacing: 0;
    color: var(--color-fg);
    font-variant-numeric: tabular-nums;
  }
  @media (width<1100px) {
    header {
      padding: 0 8px;
    }
    .end {
      gap: 6px;
      padding-left: 6px;
    }
    .turn {
      min-width: 40px;
    }
  }
</style>
