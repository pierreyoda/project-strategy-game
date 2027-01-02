<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { fn } from "storybook/test";

  import { TerrainKind } from "../../../map/terrain";
  import { BuildingState, TileVisibility } from "../../session/protocol";
  import type { TileBuilding } from "../../state/tileDetails";
  import {
    CUT_OFF_NODE_FIGURES,
    DISTRICT_OPTIONS,
    DISTRICT_TERMS,
    FIGURES,
    HILLS,
    MINE_OPTION,
    OUTPOST_OPTIONS,
    PLOT,
    RIVAL,
    SILO_OPTION,
    SPARSE,
    YOU,
    building,
    shortOf,
  } from "../tile/tileSamples";
  import { DARK, RISING } from "./peopleSamples";
  import { DISTRICT, HOLDING, LAND, RING, SEAT, viewOf } from "./settlementSamples";
  import TileInHand from "./TileInHand.svelte";

  const { Story } = defineMeta({
    title: "Game/Settlement dock/Tile in hand",
    component: TileInHand,
    tags: ["autodocs"],
    args: {
      viewer: YOU.nation,
      tint: YOU.color,
      onBuild: fn(),
      onDistrict: fn(),
      onUpgrade: fn(),
      onSwitch: fn(),
      onDemolish: fn(),
      onRaise: fn(),
    },
  });

  const mine = (level: number, overrides: Partial<TileBuilding>) => ({
    ...HILLS,
    building: building("mine", "Mine", level, overrides),
  });
</script>

<!-- as wide as the dock leaves it -->
{#snippet docked(args: ComponentProps<typeof TileInHand>)}
  <div class="w-[352px] bg-surface px-2 pb-2"><TileInHand {...args} /></div>
{/snippet}

<Story name="Built" args={{ tile: RING[1] }} template={docked} />

<Story name="Makes electricity" args={{ tile: RING[6] }} template={docked} />

<Story
  name="Highest level"
  args={{
    tile: viewOf(
      { ...DISTRICT, building: building("solar_plant", "Solar power plant", 3) },
      { upkeep: { credits: 6 }, power: 9, switched: { from: 2, to: -7 } },
    ),
  }}
  template={docked}
/>

<Story name="Under construction" args={{ tile: RING[5] }} template={docked} />

<Story
  name="Upgrading"
  args={{
    tile: viewOf(mine(2, { state: BuildingState.Upgrading, turnsLeft: 4, turnsTotal: 5 }), {
      ...FIGURES,
      endsTurn: 45,
    }),
  }}
  template={docked}
/>

<Story
  name="Halted"
  args={{ tile: viewOf(mine(2, { state: BuildingState.Halted }), { ...FIGURES, switched: undefined }) }}
  template={docked}
/>

<!-- There is not enough electricity for it next turn: it makes and uses nothing, but still asks for its share. -->
<Story
  name="No power"
  args={{
    tile: viewOf(HILLS, {
      ...FIGURES,
      short: true,
      switched: { from: -1, to: 1 },
      upgrade: { ...FIGURES.upgrade!, grid: { from: -1, to: -2 } },
    }),
  }}
  template={docked}
/>

<Story
  name="Switched off"
  args={{
    tile: viewOf(mine(2, { state: BuildingState.SwitchedOff }), {
      ...FIGURES,
      switched: { from: 1, to: -1 },
      upgrade: { ...FIGURES.upgrade!, grid: undefined },
    }),
  }}
  template={docked}
/>

<Story name="Free district" args={{ tile: viewOf(DISTRICT, { options: DISTRICT_OPTIONS }) }} template={docked} />

<!-- What there is not enough for is greyed: pointed at, it says what is missing, and for how long. -->
<Story
  name="Free district, little to pay with"
  args={{ tile: viewOf(DISTRICT, { options: shortOf(DISTRICT_OPTIONS) }) }}
  template={docked}
/>

<!-- An extractor, or a district for anything else. -->
<Story
  name="Free, on a deposit"
  args={{
    tile: viewOf(
      { ...HILLS, building: null, deposit: { resource: "metals", left: 5400, level: 3, turnsLeft: null } },
      { options: [MINE_OPTION], district: DISTRICT_TERMS },
    ),
  }}
  template={docked}
/>

<Story name="No district" args={{ tile: viewOf(LAND, { district: DISTRICT_TERMS }) }} template={docked} />

<Story
  name="District being laid out"
  args={{
    tile: viewOf({ ...DISTRICT, district: { works: { turnsLeft: 1, turnsTotal: 2 } } }, { endsTurn: 42 }),
  }}
  template={docked}
/>

<Story name="Settlement" args={{ tile: viewOf(SEAT, HOLDING) }} template={docked} />

<Story
  name="Settlement being raised"
  args={{ tile: viewOf(SEAT, { holding: { ...HOLDING.holding!, ...RISING } }) }}
  template={docked}
/>

<!-- What houses people says how many, struck through while it houses none. -->
<Story
  name="A habitat"
  args={{
    tile: viewOf(
      { ...DISTRICT, building: building("habitat", "Habitat", 1) },
      {
        upkeep: { credits: 2 },
        power: -1,
        housing: 2000,
        switched: { from: 2, to: 3 },
        upgrade: {
          cost: { credits: 400, metals: 200 },
          turns: 4,
          upkeep: { credits: 4 },
          power: -2,
          housing: 5000,
          grid: { from: 2, to: 1 },
        },
      },
    ),
  }}
  template={docked}
/>

<Story
  name="Settlement without electricity"
  args={{
    tile: viewOf(SEAT, {
      holding: {
        ...DARK,
        own: { electricity: -2 },
        dark: true,
        nextDistrict: {
          settlement: 0,
          sites: [],
          rings: 1,
          terms: null,
          refusal: "its level, colony, takes 4 districts at most",
          housing: 500,
        },
      },
    }),
  }}
  template={docked}
/>

<!-- Further out, a district claims the land it goes on. -->
<Story
  name="No district, on nobody's land"
  args={{ tile: viewOf({ ...LAND, owner: null, ground: null }, { district: DISTRICT_TERMS }) }}
  template={docked}
/>

<!-- On the second ring: an outpost would take the tile for good. -->
<Story
  name="A district, or an outpost"
  args={{
    tile: viewOf(
      { ...LAND, owner: null, ground: null, outpostSite: { refusal: null, beside: [] } },
      { district: DISTRICT_TERMS, outposts: OUTPOST_OPTIONS },
    ),
  }}
  template={docked}
/>

<!-- No more districts for now, but an outpost, and what goes with the one next to it once that is built. -->
<Story
  name="Room for an outpost"
  args={{
    tile: viewOf(
      { ...PLOT, owner: null, ground: null, outpostSite: { refusal: null, beside: [] } },
      {
        outposts: [
          { ...SILO_OPTION, refusal: "the outpost next to the tile is still being built" },
          ...OUTPOST_OPTIONS,
        ],
      },
    ),
  }}
  template={docked}
/>

<Story
  name="Outpost, cut off"
  args={{
    tile: viewOf(
      { ...PLOT, building: building("logistics_node", "Logistics node", 1, { outpost: true, cutOff: true }) },
      CUT_OFF_NODE_FIGURES,
    ),
  }}
  template={docked}
/>

<Story
  name="A rival's building"
  args={{ tile: viewOf({ ...HILLS, owner: RIVAL, building: building("solar_plant", "Solar power plant", 1) }) }}
  template={docked}
/>

<Story
  name="Water"
  args={{ tile: viewOf({ ...SPARSE, terrain: TerrainKind.ShallowWater, terrainName: "Shallow water" }) }}
  template={docked}
/>

<Story
  name="Unexplored"
  args={{
    tile: viewOf({
      ...SPARSE,
      terrain: null,
      terrainName: "Unexplored",
      visibility: TileVisibility.Unexplored,
      sphere: null,
    }),
  }}
  template={docked}
/>

<!-- While a turn resolves: the orders are the next turn's, so every one says why it waits. -->
<Story name="Orders waiting" args={{ tile: RING[1], unavailable: "Wait for the turn to resolve" }} template={docked} />
