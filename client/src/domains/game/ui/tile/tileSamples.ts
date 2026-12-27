import { TerrainKind } from "../../../map/terrain";
import { nationColor } from "../../nations";
import { type OutpostLevelMeta, TileVisibility } from "../../session/protocol";
import { lackingOf, stocksOf } from "../../state/stocks";
import type { SlotFigures, SlotOption, TileBuilding, TileDetails, TileNation } from "../../state/tileDetails";

/** Tiles for the stories, as the UI kit's Tile inspector board draws them. */

export const YOU: TileNation = { nation: 0, name: "Nation 1", color: nationColor(0) };
export const RIVAL: TileNation = { nation: 1, name: "Nation 2", color: nationColor(1) };

/** The board's tile: hills with a level 2 mine, every row the projection does not carry yet filled in. */
export const HILLS: TileDetails = {
  index: 4 * 40 + 8,
  coords: { col: 17, row: 10 },
  terrain: TerrainKind.Hills,
  terrainName: "Hills",
  elevation: 412,
  visibility: TileVisibility.Visible,
  owner: YOU,
  sphere: YOU,
  settlement: null,
  ground: null,
  supplied: true,
  road: true,
  hasDeposit: true,
  district: null,
  districtOffer: null,
  districtLater: null,
  outpostSite: null,
  building: {
    id: 0,
    template: "mine",
    type: "mine",
    name: "Mine",
    level: 2,
    sprite: "mine_2",
    levels: 3,
    state: 0,
    turnsLeft: 0,
    turnsTotal: 0,
    outpost: false,
    beside: null,
    cutOff: false,
  },
  movementCost: 2,
  defense: 0.25,
  deposit: { resource: "metals", left: 340, level: 2, turnsLeft: 43 },
  yields: { metals: 3 },
};

/** What the game itself can tell of a tile today: no figures beyond the projection's. */
export const SPARSE: TileDetails = {
  index: 12,
  coords: { col: 12, row: 0 },
  terrain: TerrainKind.Flat,
  terrainName: "Flat",
  elevation: 86,
  visibility: TileVisibility.Fogged,
  owner: null,
  sphere: YOU,
  settlement: null,
  ground: null,
  supplied: false,
  road: false,
  hasDeposit: false,
  district: null,
  districtOffer: null,
  districtLater: null,
  outpostSite: null,
  building: null,
};

/** The nation's own flat land next to its capital, with nothing on it. */
export const PLOT: TileDetails = {
  ...SPARSE,
  coords: { col: 16, row: 9 },
  visibility: TileVisibility.Visible,
  owner: YOU,
  ground: { settlement: 0, name: "Landfall", as: "land" },
};

/** A building as the panels get it, with nothing under way unless the story says otherwise. */
export const building = (
  type: string,
  name: string,
  level: number,
  overrides: Partial<TileBuilding> = {},
): TileBuilding => ({
  id: 0,
  template: type,
  type,
  name,
  level,
  sprite: `${type}_${Math.max(level, 1)}`,
  levels: 3,
  state: 0,
  turnsLeft: 0,
  turnsTotal: 0,
  outpost: false,
  beside: null,
  cutOff: false,
  ...overrides,
});

const option = (type: string, figures: Omit<SlotOption, "template" | "type" | "sprite">): SlotOption => ({
  template: type,
  type,
  sprite: `${type}_1`,
  ...figures,
});

export const MINE_OPTION = option("mine", {
  cost: { credits: 200, metals: 100 },
  turns: 3,
  favoured: "Deposit",
  output: { metals: 5 },
  upkeep: { credits: 2 },
  grid: { from: 2, to: 1 },
});

/** What a district takes, as in the default scenario. */
export const DISTRICT_OPTIONS: SlotOption[] = [
  option("solar_plant", {
    cost: { credits: 500, metals: 250 },
    turns: 4,
    upkeep: { credits: 2 },
    grid: { from: 2, to: 5 },
  }),
  option("oil_plant", {
    cost: { credits: 350, metals: 200 },
    turns: 3,
    upkeep: { credits: 3, oil: 2 },
    grid: { from: 2, to: 8 },
  }),
  option("fission_reactor", {
    cost: { credits: 1200, metals: 600 },
    turns: 8,
    upkeep: { credits: 12, water: 4, uranium: 1 },
    grid: { from: 2, to: 22 },
  }),
  option("workshop", {
    cost: { credits: 250, metals: 120 },
    turns: 3,
    output: { credits: 12 },
    upkeep: { metals: 2 },
    grid: { from: 2, to: 0 },
  }),
  option("recycling_plant", {
    cost: { credits: 300, metals: 100 },
    turns: 3,
    output: { metals: 3 },
    upkeep: { credits: 3 },
    grid: { from: 2, to: -1 },
  }),
  option("farm", {
    cost: { credits: 200, metals: 80 },
    turns: 3,
    output: { food: 6 },
    upkeep: { credits: 2, water: 1 },
    grid: { from: 2, to: 1 },
  }),
  option("habitat", {
    cost: { credits: 250, metals: 120 },
    turns: 3,
    upkeep: { credits: 2 },
    housing: 2000,
    grid: { from: 2, to: 1 },
  }),
];

const does = (overrides: Partial<OutpostLevelMeta>): OutpostLevelMeta => ({
  supply: null,
  sight: 2,
  opensLand: false,
  stopsRivals: false,
  shelters: 0,
  ...overrides,
});

/** What empty ground in supply takes, as in the default scenario, for a nation with an outpost already. */
export const OUTPOST_OPTIONS: SlotOption[] = [
  option("extraction_node", {
    cost: { credits: 250, metals: 120 },
    turns: 3,
    upkeep: { credits: 2 },
    grid: { from: 2, to: 1 },
    outpost: does({ opensLand: true }),
  }),
  option("logistics_node", {
    cost: { credits: 300, metals: 140 },
    turns: 3,
    upkeep: { credits: 3 },
    grid: { from: 2, to: 1 },
    outpost: does({ supply: 5 }),
  }),
  option("observation_post", {
    cost: { credits: 150, metals: 60 },
    turns: 2,
    upkeep: { credits: 1 },
    outpost: does({ sight: 5 }),
  }),
  option("fort", {
    cost: { credits: 350, metals: 220 },
    turns: 4,
    upkeep: { credits: 3 },
    outpost: does({ stopsRivals: true, sight: 3, shelters: 2 }),
  }),
];

/** What goes with a logistics node, on a tile next to it. */
export const SILO_OPTION: SlotOption = option("oil_silo", {
  cost: { credits: 200, metals: 100 },
  turns: 3,
  upkeep: { credits: 2 },
  stores: { oil: 150 },
});

/** A level 1 silo's. */
export const SILO_FIGURES: SlotFigures = {
  output: {},
  upkeep: { credits: 2 },
  power: 0,
  stores: { oil: 150 },
  upgrade: {
    cost: { credits: 300, metals: 150 },
    turns: 3,
    output: {},
    upkeep: { credits: 3 },
    power: 0,
    stores: { oil: 300 },
  },
};

/** What goes with a fort, on a tile next to it. */
export const FACTORY_OPTIONS: SlotOption[] = [
  option("small_arms_factory", {
    cost: { credits: 250, metals: 150 },
    turns: 3,
    output: { small_arms: 300 },
    upkeep: { credits: 3, metals: 3 },
    grid: { from: 2, to: 1 },
    stores: { small_arms: 3000 },
  }),
  option("vehicle_factory", {
    cost: { credits: 400, metals: 250 },
    turns: 4,
    output: { vehicles: 1 },
    upkeep: { credits: 5, metals: 5 },
    grid: { from: 2, to: 0 },
    stores: { vehicles: 30 },
  }),
];

/** A level 1 vehicle factory's. */
export const FACTORY_FIGURES: SlotFigures = {
  output: { vehicles: 1 },
  upkeep: { credits: 5, metals: 5 },
  power: -2,
  stores: { vehicles: 30 },
  switched: { from: 1, to: 3 },
  upgrade: {
    cost: { credits: 600, metals: 400 },
    turns: 5,
    output: { vehicles: 2 },
    upkeep: { credits: 7, metals: 9 },
    power: -3,
    stores: { vehicles: 60 },
    grid: { from: 1, to: 0 },
  },
};

/** A level 1 logistics node's. */
export const NODE_FIGURES: SlotFigures = {
  output: {},
  upkeep: { credits: 3 },
  power: -1,
  outpost: does({ supply: 5 }),
  switched: { from: 2, to: 3 },
  upgrade: {
    cost: { credits: 400, metals: 200 },
    turns: 4,
    output: {},
    upkeep: { credits: 5 },
    power: -2,
    outpost: does({ supply: 8 }),
    grid: { from: 2, to: 1 },
  },
};

/** Likewise, cut off: no order changes anything to the electricity. */
export const CUT_OFF_NODE_FIGURES: SlotFigures = {
  ...NODE_FIGURES,
  switched: undefined,
  upgrade: NODE_FIGURES.upgrade && { ...NODE_FIGURES.upgrade, grid: undefined },
};

export const DISTRICT_TERMS = { settlement: 0, cost: { credits: 150, metals: 60 }, turns: 2, housing: 500 };

/** A level 2 mine's. */
export const FIGURES: SlotFigures = {
  output: { metals: 8 },
  upkeep: { credits: 3 },
  power: -2,
  switched: { from: 2, to: 4 },
  upgrade: {
    cost: { credits: 450, metals: 250 },
    turns: 5,
    output: { metals: 12 },
    upkeep: { credits: 5 },
    power: -3,
    grid: { from: 2, to: 1 },
  },
};

/** What a nation has left early on: credits and metals coming in, no uranium, and little room for small arms. */
export const THIN_STOCKS = {
  ...stocksOf(null, 0),
  credits: { quantity: 260, income: 22, depletion: 6, limit: null },
  metals: { quantity: 120, income: 4, depletion: 1, limit: null },
  small_arms: { quantity: 1000, income: 300, depletion: 0, limit: 2500 },
};

/** The same choices with that little to pay for them. */
export const shortOf = (options: readonly SlotOption[]): SlotOption[] =>
  options.map((option) => {
    const lacking = lackingOf(option.cost ?? {}, THIN_STOCKS);
    return lacking.length > 0 ? { ...option, lacking } : option;
  });
