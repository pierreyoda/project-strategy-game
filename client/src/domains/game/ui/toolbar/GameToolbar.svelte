<script lang="ts">
  import { EQUIPMENT, RESOURCES, type ResourceStock, type StoredResource } from "../../resources";
  import type { GridMeta } from "../../session/protocol";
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
  };
  const { turn, resources, grid, people, concepts, onGrid }: GameToolbarProps = $props();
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
  <div class="turn">
    Turn
    <span>{turn}</span>
  </div>
</header>

<style lang="postcss">
  /* the project's stylesheet rather than "tailwindcss", for `@apply` to know its design tokens */
  @reference "../../../../index.css";

  header {
    @apply flex h-12 w-full items-center justify-between border-b border-line bg-surface/90 px-2 backdrop-blur-md;
  }

  ul {
    @apply flex h-full;
  }

  .people {
    @apply mr-1.5 border-r border-line pr-1.5;
  }

  .apart {
    @apply ml-1.5 border-l border-line pl-1.5;
  }

  .turn {
    @apply flex items-baseline gap-1.5 px-2.5 font-display text-2xs font-semibold tracking-widest text-fg-subtle uppercase;
    span {
      @apply text-xl font-bold tracking-normal text-fg tabular-nums;
    }
  }
</style>
