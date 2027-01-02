<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";

  import type { ResourceStock, StoredResource } from "../../resources";
  import { NO_GRID } from "../../state/grid";
  import { lookupGameConcept } from "../../concepts";
  import ConceptCard from "./ConceptCard.svelte";
  import ResourceBreakdown from "./ResourceBreakdown.svelte";

  const { Story } = defineMeta({
    title: "Game/Concepts/Resource breakdown",
    component: ResourceBreakdown,
    tags: ["autodocs"],
  });

  const NONE: ResourceStock = { quantity: 0, income: 0, depletion: 0, limit: null };
  const stocks = (held: Partial<Record<StoredResource, ResourceStock>>): Record<StoredResource, ResourceStock> => ({
    credits: NONE,
    water: NONE,
    food: NONE,
    metals: NONE,
    oil: NONE,
    uranium: NONE,
    small_arms: NONE,
    vehicles: NONE,
    ...held,
  });
</script>

<!-- the width of a concept card, whose figures these are -->
{#snippet carded(args: ComponentProps<typeof ResourceBreakdown>)}
  {@const concept = lookupGameConcept(args.resource)}
  {#if concept}<ConceptCard {concept}>
      <ResourceBreakdown {...args} />
    </ConceptCard>{/if}
{/snippet}

<!-- Outposts and divisions on their own lines, out of what is consumed. -->
<Story
  name="Credits"
  args={{
    resource: "credits",
    stocks: stocks({ credits: { quantity: 1240, income: 52, depletion: 20, limit: null } }),
    grid: NO_GRID,
    outposts: { credits: -5 },
    divisions: { credits: 6 },
  }}
  template={carded}
/>

<Story
  name="Running out"
  args={{
    resource: "credits",
    stocks: stocks({ credits: { quantity: 30, income: 12, depletion: 20, limit: null } }),
    grid: NO_GRID,
    divisions: { credits: 6 },
  }}
  template={carded}
/>

<!-- There is only room for so much oil. -->
<Story
  name="Oil, filling up"
  args={{
    resource: "oil",
    stocks: stocks({ oil: { quantity: 54, income: 5, depletion: 0, limit: 100 } }),
    grid: NO_GRID,
  }}
  template={carded}
/>

<!-- Its wells pump what the turn uses, and no more. -->
<Story
  name="Oil, full"
  args={{
    resource: "oil",
    stocks: stocks({ oil: { quantity: 100, income: 2, depletion: 2, limit: 100 } }),
    grid: NO_GRID,
  }}
  template={carded}
/>
