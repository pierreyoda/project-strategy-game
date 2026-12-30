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

  import { idle, learned, midway } from "../research/researchSamples";
  import { midGame, midGameGrid, midGamePeople } from "./toolbarSamples";
  const { Story } = defineMeta({
    title: "Game/Toolbar",
    component: GameToolbar,
    tags: ["autodocs"],
    parameters: {
      layout: "fullscreen",
    },
  });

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
    research: { research: midway, open: false, onToggle: () => {} },
  }}
/>

<!-- Its screen open, and nothing being researched: the flask turns red. -->
<Story
  name="Research"
  args={{
    turn: 42,
    resources: midGame,
    grid: midGameGrid,
    people: midGamePeople,
    market: { open: false, onToggle: () => {} },
    research: { research: midway, open: true, onToggle: () => {} },
  }}
/>
<Story
  name="Nothing researched"
  args={{
    turn: 42,
    resources: midGame,
    grid: midGameGrid,
    people: midGamePeople,
    market: { open: false, onToggle: () => {} },
    research: { research: idle, open: false, onToggle: () => {} },
  }}
/>

<!-- In a scenario without a market nor research. -->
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
    research: { research: learned, open: false, onToggle: () => {} },
  }}
/>
