<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";

  import { type ResourceStock, type StoredResource, formatQuantity } from "../../resources";
  import type { GridMeta } from "../../session/protocol";
  import type { NationPeople } from "../../state/people";
  import { createConceptChain } from "../concepts/chain.svelte";
  import ConceptChain from "../concepts/ConceptChain.svelte";
  import PeopleBreakdown from "../concepts/PeopleBreakdown.svelte";
  import ResourceBreakdown from "../concepts/ResourceBreakdown.svelte";
  import { heldText } from "../grid/gridText";
  import GameToolbar from "./GameToolbar.svelte";

  const { Story } = defineMeta({
    title: "Game/Toolbar",
    component: GameToolbar,
    tags: ["autodocs"],
    parameters: {
      layout: "fullscreen",
    },
  });

  const midGame: Record<StoredResource, ResourceStock> = {
    credits: { quantity: 1240, income: 52, depletion: 14, limit: null },
    water: { quantity: 860, income: 20, depletion: 8, limit: null },
    food: { quantity: 512, income: 30, depletion: 36, limit: null },
    metals: { quantity: 96, income: 3, depletion: 5, limit: null },
    oil: { quantity: 54, income: 5, depletion: 0, limit: 100 },
    uranium: { quantity: 7, income: 1, depletion: 0, limit: null },
    small_arms: { quantity: 4800, income: 300, depletion: 0, limit: 6000 },
    vehicles: { quantity: 12, income: 1, depletion: 0, limit: 60 },
  };
  const midGameGrid: GridMeta = { supply: 18, demand: 15, settlements: 4, coming: -2, short: [], dark: [] };

  const midGamePeople: NationPeople = {
    count: 5120,
    change: 151,
    housing: 6500,
    changes: { credits: 12, food: -6, water: -3 },
    wants: ["food"],
    settlements: [
      { id: 0, name: "Landfall", count: 3796, change: 151 },
      { id: 1, name: "Outreach", count: 1324, change: 0 },
    ],
  };

  // quantities are `u32` in the `core` crate, as people are
  const extremes: Record<StoredResource, ResourceStock> = {
    credits: { quantity: 4294967295, income: 0, depletion: 0, limit: null },
    water: { quantity: 0, income: 0, depletion: 0, limit: null },
    food: { quantity: 0, income: 0, depletion: 1200, limit: null },
    metals: { quantity: 1250000, income: 120000, depletion: 120000, limit: null },
    oil: { quantity: 9, income: 0, depletion: 0, limit: null },
    uranium: { quantity: 0, income: 0, depletion: 0, limit: null },
    small_arms: { quantity: 570000, income: 45000, depletion: 0, limit: 600000 },
    vehicles: { quantity: 90, income: 0, depletion: 0, limit: 30 },
  };
  const extremesPeople: NationPeople = {
    count: 1240000,
    change: -62000,
    housing: 0,
    changes: {},
    wants: ["food", "water", "housing"],
    settlements: [],
  };
  const extremesGrid: GridMeta = { supply: 1200, demand: 4500, settlements: 800, coming: 0, short: [3, 4], dark: [] };
</script>

<script lang="ts">
  const concepts = createConceptChain();
</script>

<Story
  name="Mid game"
  args={{
    turn: 42,
    resources: midGame,
    grid: midGameGrid,
    people: midGamePeople,
    market: { open: false, onToggle: () => {} },
  }}
/>

<!-- In a scenario without a market. -->
<Story name="No market" args={{ turn: 42, resources: midGame, grid: midGameGrid, people: midGamePeople }} />

<!-- As the game wires it: rest on a figure for its card, its stock as of this turn under the summary. -->
<!-- `asChild`: the story is the markup below, not the toolbar given it as children -->
<Story name="With concept cards" asChild>
  <div class="h-[480px] bg-ground">
    <GameToolbar turn={42} resources={midGame} grid={midGameGrid} people={midGamePeople} {concepts} onGrid={() => {}} />
  </div>
  <ConceptChain
    chain={concepts}
    meta={(concept) =>
      concept.id === "population"
        ? formatQuantity(midGamePeople.count)
        : concept.resource && heldText(concept.resource, midGame, midGameGrid)}
  >
    {#snippet extra(concept)}
      {#if concept.id === "population"}
        <PeopleBreakdown people={midGamePeople} />
      {:else if concept.resource}
        <ResourceBreakdown resource={concept.resource} stocks={midGame} grid={midGameGrid} divisions={{ credits: 6 }} />
      {/if}
    {/snippet}
  </ConceptChain>
</Story>

<Story
  name="Extremes"
  args={{
    turn: 1337,
    resources: extremes,
    grid: extremesGrid,
    people: extremesPeople,
    market: { open: true, onToggle: () => {} },
  }}
/>
