<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";

  import { buildingDrawing } from "../../../map/entities";
  import type { LairView } from "../../state/raiders";
  import LairCard from "./LairCard.svelte";

  const { Story } = defineMeta({
    title: "Game/Raiders/Lair card",
    component: LairCard,
    tags: ["autodocs"],
    parameters: { layout: "fullscreen" },
  });

  const CAMP: LairView = {
    tile: 0,
    name: "Bandit camp",
    level: 2,
    levels: 3,
    color: 0x8a4b1f,
    sends: 4,
    finds: [
      { resource: "credits", amount: 564, stolen: 164, lost: 0 },
      { resource: "metals", amount: 200, stolen: 0, lost: 0 },
    ],
    truce: null,
    seen: { strength: 320, keeps: 400, risesIn: 18, guards: [{ name: "Bandit band", count: 2 }] },
  };
  const NEST: LairView = {
    tile: 0,
    name: "Alien nest",
    level: 3,
    levels: 3,
    color: 0x6f38c9,
    sends: 5,
    finds: [{ resource: "research", amount: 160, stolen: 0, lost: 0 }],
    truce: null,
    seen: {
      strength: 610,
      keeps: 750,
      risesIn: null,
      guards: [
        { name: "Alien swarm", count: 2 },
        { name: "Alien brute", count: 1 },
      ],
    },
  };
</script>

{#snippet onMap(args: ComponentProps<typeof LairCard>)}
  {@const { lair } = args}
  {@const key = lair.name === "Alien nest" ? "alien_nest" : "bandit_camp"}
  <!-- stands in for the map -->
  <div class="flex bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)] p-8">
    <LairCard
      entities={[{ id: 0, tile: 0, tint: lair.color, ...buildingDrawing(`${key}_${lair.level}`, lair.level)! }]}
      {...args}
    />
  </div>
{/snippet}

<Story name="A camp in sight" args={{ lair: CAMP }} template={onMap} />
<Story name="A nest at its last level" args={{ lair: NEST }} template={onMap} />
<Story name="Out of sight" args={{ lair: { ...CAMP, seen: null, finds: CAMP.finds.slice(1) } }} template={onMap} />
<!-- A division is selected, which is too worn to enter it. -->
<Story
  name="Out of reach of a worn division"
  args={{ lair: CAMP, refusal: "it takes a division with 3 active companies" }}
  template={onMap}
/>
<Story
  name="No room for all of it"
  args={{ lair: { ...CAMP, finds: [CAMP.finds[0], { ...CAMP.finds[1], lost: 120 }] } }}
  template={onMap}
/>
<Story name="While its raiders were paid" args={{ lair: { ...CAMP, truce: 12 } }} template={onMap} />
