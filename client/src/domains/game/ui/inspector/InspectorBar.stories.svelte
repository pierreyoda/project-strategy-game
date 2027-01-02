<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { fn } from "storybook/test";

  import { SettlementStage } from "../../../map/entities";
  import { TerrainKind } from "../../../map/terrain";
  import { BuildingState, TileVisibility } from "../../session/protocol";
  import { type SlotFigures, type TileBuilding, type TileDetails, slotOf } from "../../state/tileDetails";
  import { DARK, GROWING } from "../settlement/peopleSamples";
  import {
    CUT_OFF_NODE_FIGURES,
    DISTRICT_OPTIONS,
    DISTRICT_TERMS,
    FACTORY_FIGURES,
    FACTORY_OPTIONS,
    FIGURES,
    HILLS,
    MINE_OPTION,
    NODE_FIGURES,
    OUTPOST_OPTIONS,
    PLOT,
    RIVAL,
    SILO_FIGURES,
    SILO_OPTION,
    SPARSE,
    YOU,
    building,
    shortOf,
  } from "../tile/tileSamples";
  import InspectorBar from "./InspectorBar.svelte";

  const { Story } = defineMeta({
    title: "Game/Inspector bar",
    component: InspectorBar,
    tags: ["autodocs"],
    args: {
      viewer: YOU.nation,
      tint: YOU.color,
      onBuild: fn(),
      onDistrict: fn(),
      onUpgrade: fn(),
      onSwitch: fn(),
      onDemolish: fn(),
      onPreview: fn(),
      onClose: fn(),
    },
    parameters: { layout: "fullscreen" },
  });

  /** A tile with its slot read as the game reads it. */
  const tile = (details: TileDetails, figures?: SlotFigures) => ({
    details,
    slot: slotOf(details, YOU.nation),
    figures,
  });
  const mine = (level: number, overrides: Partial<TileBuilding>) => ({
    ...HILLS,
    building: building("mine", "Mine", level, overrides),
  });
  const DISTRICT: TileDetails = {
    ...PLOT,
    district: { works: null },
    ground: { settlement: 0, name: "Landfall", as: "district" },
  };
  /** Nobody's land, watched and in supply. */
  const OPEN: TileDetails = {
    ...SPARSE,
    visibility: TileVisibility.Visible,
    supplied: true,
    outpostSite: { refusal: null, beside: [] },
  };
  const node = (level: number, overrides: Partial<TileBuilding> = {}): TileDetails => ({
    ...OPEN,
    owner: YOU,
    building: building("logistics_node", "Logistics node", level, { outpost: true, ...overrides }),
  });
  const factory = (level: number, overrides: Partial<TileBuilding> = {}): TileDetails => ({
    ...OPEN,
    owner: YOU,
    building: building("vehicle_factory", "Vehicle factory", level, { beside: "Fort", ...overrides }),
  });
  const silo = (level: number, overrides: Partial<TileBuilding> = {}): TileDetails => ({
    ...OPEN,
    owner: YOU,
    building: building("oil_silo", "Oil silo", level, { beside: "Logistics node", ...overrides }),
  });
</script>

<!-- centred on the bottom edge, as the game holds it; the column narrows the way a small window does -->
{#snippet docked(args: ComponentProps<typeof InspectorBar>)}
  <div class="flex min-h-60 items-end justify-center bg-[#3d5236] p-4">
    <InspectorBar {...args} />
  </div>
{/snippet}

<!-- The board's tile, with the figures the projection does not carry yet: movement and defense. -->
<Story name="Built" args={tile(HILLS, FIGURES)} template={docked} />

<Story
  name="Free, on a deposit"
  args={tile(
    { ...HILLS, building: null, deposit: { resource: "metals", left: 5400, level: 3, turnsLeft: null } },
    { options: [MINE_OPTION] },
  )}
  template={docked}
/>

<!-- A deposit next to a settlement: an extractor, or a district for anything else. -->
<Story
  name="Two choices"
  args={tile(
    { ...HILLS, building: null, ground: PLOT.ground, movementCost: undefined, defense: undefined },
    { options: [MINE_OPTION], district: DISTRICT_TERMS },
  )}
  template={docked}
/>

<Story
  name="No district"
  args={{ ...tile(PLOT, { district: DISTRICT_TERMS }), slot: { state: "land" } }}
  template={docked}
/>

<!-- More choices than the bar has room for: they open as a tray above it. -->
<Story name="Free district" args={tile(DISTRICT, { options: DISTRICT_OPTIONS })} template={docked} />

<!-- What there is not enough for is greyed: pointed at, it says what is missing, and for how long. -->
<Story
  name="Free district, little to pay with"
  args={tile(DISTRICT, { options: shortOf(DISTRICT_OPTIONS) })}
  template={docked}
/>

<Story
  name="District being laid out"
  args={tile({ ...DISTRICT, district: { works: { turnsLeft: 1, turnsTotal: 2 } } }, { endsTurn: 42 })}
  template={docked}
/>

<Story
  name="Under construction"
  args={tile(mine(0, { state: BuildingState.UnderConstruction, turnsLeft: 2, turnsTotal: 3 }), { endsTurn: 43 })}
  template={docked}
/>

<Story
  name="Upgrading"
  args={tile(mine(2, { state: BuildingState.Upgrading, turnsLeft: 4, turnsTotal: 5 }), FIGURES)}
  template={docked}
/>

<Story name="Halted" args={tile(mine(2, { state: BuildingState.Halted }), FIGURES)} template={docked} />

<!-- There is not enough electricity for it next turn: what keeps the turn from ending. -->
<Story
  name="No power"
  args={tile(HILLS, {
    ...FIGURES,
    short: true,
    switched: { from: -1, to: 1 },
    upgrade: { ...FIGURES.upgrade!, grid: { from: -1, to: -2 } },
  })}
  template={docked}
/>

<Story
  name="Switched off"
  args={tile(mine(2, { state: BuildingState.SwitchedOff }), {
    ...FIGURES,
    switched: { from: 1, to: -1 },
    upgrade: { ...FIGURES.upgrade!, grid: undefined },
  })}
  template={docked}
/>

<Story
  name="Highest level"
  args={tile(
    { ...DISTRICT, building: building("solar_plant", "Solar power plant", 3) },
    { upkeep: { credits: 6 }, power: 9, switched: { from: 2, to: -7 } },
  )}
  template={docked}
/>

<Story
  name="Settlement"
  args={tile(
    {
      ...PLOT,
      settlement: { id: 0, name: "Landfall", stage: SettlementStage.Colony, capital: true },
      ground: { settlement: 0, name: "Landfall", as: "seat" },
    },
    { holding: { ...GROWING, own: { electricity: -2 }, dark: false, nextDistrict: null } },
  )}
  template={docked}
/>

<!-- The nation's own settlement, or a tile of its ring: the way into the settlement dock. -->
<Story
  name="Opens a settlement"
  args={{
    ...tile({ ...HILLS, movementCost: undefined, defense: undefined, ground: PLOT.ground }, FIGURES),
    onOpen: fn(),
  }}
  template={docked}
/>

<Story
  name="Settlement without electricity"
  args={tile(
    { ...PLOT, settlement: { id: 0, name: "Landfall", stage: SettlementStage.Town, capital: true } },
    { holding: { ...DARK, own: { electricity: -4 }, dark: true, nextDistrict: null } },
  )}
  template={docked}
/>

<Story
  name="A rival's building"
  args={tile({ ...HILLS, owner: RIVAL, building: building("solar_plant", "Solar power plant", 1) })}
  template={docked}
/>

<!-- An empty tile takes an outpost: what each does, and what it costs with those the nation has. -->
<Story name="Room for an outpost" args={tile(OPEN, { outposts: OUTPOST_OPTIONS })} template={docked} />

<!-- Two tiles from a settlement that has no room left next to it: either can have the tile. -->
<Story
  name="Room for a district or an outpost"
  args={{ ...tile(OPEN, { district: DISTRICT_TERMS, outposts: OUTPOST_OPTIONS }), slot: { state: "land" } }}
  template={docked}
/>

<!-- Next to a logistics node: what goes with it comes first. -->
<Story
  name="Room beside an outpost"
  args={tile(OPEN, { outposts: [SILO_OPTION, ...OUTPOST_OPTIONS] })}
  template={docked}
/>

<!-- What goes with it has to wait, and says so where its figures would be. -->
<Story
  name="Beside an outpost being built"
  args={tile(OPEN, {
    outposts: [{ ...SILO_OPTION, refusal: "the outpost next to the tile is still being built" }, ...OUTPOST_OPTIONS],
  })}
  template={docked}
/>

<!-- The nation can have no more outposts, which what goes with them is not. -->
<Story name="Room for a silo alone" args={tile(OPEN, { outposts: [SILO_OPTION] })} template={docked} />

<Story name="Oil silo" args={tile(silo(1), SILO_FIGURES)} template={docked} />

<!-- Its node stopped, and it with it: what it holds is not lost. -->
<Story name="Oil silo, cut off" args={tile(silo(1, { cutOff: true }), SILO_FIGURES)} template={docked} />

<!-- Next to a fort: the two factories, then the outposts. -->
<Story
  name="Room beside a fort"
  args={tile(OPEN, { outposts: [...FACTORY_OPTIONS, ...OUTPOST_OPTIONS] })}
  template={docked}
/>

<Story name="Vehicle factory" args={tile(factory(1), FACTORY_FIGURES)} template={docked} />

<!-- It stays open for its credits and its electricity, and takes no metals. -->
<Story
  name="Vehicle factory, its stock full"
  args={tile(factory(1), { ...FACTORY_FIGURES, full: ["vehicles"] })}
  template={docked}
/>

<!-- Two tiles from a settlement: too soon for a district, and no ground for an outpost as things stand. -->
<Story
  name="Left to a settlement's districts"
  args={tile({
    ...OPEN,
    districtLater: "Landfall",
    outpostSite: { refusal: "a rival's unit is too close", beside: [] },
  })}
  template={docked}
/>

<Story
  name="No outpost, out of supply"
  args={tile({ ...OPEN, supplied: false, outpostSite: { refusal: "it is out of supply", beside: [] } })}
  template={docked}
/>

<Story name="Logistics node" args={tile(node(1), NODE_FIGURES)} template={docked} />

<Story
  name="Logistics node, cut off"
  args={tile({ ...node(1, { cutOff: true }), supplied: false }, CUT_OFF_NODE_FIGURES)}
  template={docked}
/>

<Story
  name="Outpost being built, cut off"
  args={tile(
    {
      ...node(0, { state: BuildingState.UnderConstruction, turnsLeft: 2, turnsTotal: 3, cutOff: true }),
      supplied: false,
    },
    { endsTurn: 43 },
  )}
  template={docked}
/>

<!-- Why the nation's own land takes nothing: a settlement is too far for a district. -->
<Story name="Out of reach" args={tile({ ...PLOT, ground: null })} template={docked} />

<!-- Nothing can be built on it, which goes without saying: no building part. -->
<Story
  name="Water"
  args={tile({ ...SPARSE, terrain: TerrainKind.ShallowWater, terrainName: "Shallow water" })}
  template={docked}
/>

<Story
  name="Unexplored"
  args={tile({
    ...SPARSE,
    terrain: null,
    terrainName: "Unexplored",
    visibility: TileVisibility.Unexplored,
    sphere: null,
  })}
  template={docked}
/>

<!-- While a turn resolves: the orders are the next turn's, so every one says why it waits. -->
<Story
  name="Orders waiting"
  args={{ ...tile(HILLS, FIGURES), unavailable: "Wait for the turn to resolve" }}
  template={docked}
/>
