<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { fn } from "storybook/test";

  import type { RoadDraft } from "../../state/roads";
  import { lackingOf } from "../../state/stocks";
  import { THIN_STOCKS } from "../tile/tileSamples";
  import RoadBar from "./RoadBar.svelte";

  const { Story } = defineMeta({
    title: "Game/Road bar",
    component: RoadBar,
    tags: ["autodocs"],
    args: { onLay: fn(), onDrop: fn() },
    parameters: { layout: "fullscreen" },
  });

  const NONE: RoadDraft = {
    title: "Nothing planned",
    hint: "Pick where it starts: a settlement, a building, an outpost or another road.",
    refused: false,
    road: null,
  };
  const STARTED: RoadDraft = { ...NONE, title: "From Landfall", hint: "Point at where it goes." };
  const PLANNED: RoadDraft = {
    ...STARTED,
    title: "Landfall to the mine",
    road: {
      tiles: 8,
      turns: 8,
      cost: { credits: 220, metals: 110 },
      walk: { before: 13, after: 5 },
      lacking: [],
    },
  };
</script>

{#snippet over(args: ComponentProps<typeof RoadBar>)}
  <!-- stands in for the map, which the bar's glass lets show through -->
  <div
    class="flex justify-center bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)] p-8"
  >
    <RoadBar {...args} />
  </div>
{/snippet}

<Story name="Nothing planned" args={{ draft: NONE }} template={over} />
<Story name="Started" args={{ draft: STARTED }} template={over} />
<Story name="Planned" args={{ draft: PLANNED }} template={over} />
<Story
  name="One tile"
  args={{
    draft: {
      ...PLANNED,
      title: "Landfall to tile 12, 7",
      road: {
        tiles: 1,
        turns: 1,
        cost: { credits: 20, metals: 10 },
        walk: { before: 1, after: 0.5 },
        lacking: [],
      },
    },
  }}
  template={over}
/>
<Story
  name="Cannot be paid for"
  args={{
    draft: {
      ...PLANNED,
      road: PLANNED.road && { ...PLANNED.road, lacking: lackingOf(PLANNED.road.cost, THIN_STOCKS) },
    },
  }}
  template={over}
/>
<Story
  name="No way there"
  args={{ draft: { ...STARTED, hint: "There is no way for a road there.", refused: true } }}
  template={over}
/>
<Story
  name="While the turn resolves"
  args={{ draft: PLANNED, unavailable: "Wait for the turn to resolve" }}
  template={over}
/>
