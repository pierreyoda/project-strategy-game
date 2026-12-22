import { SettlementStage } from "../../../map/entities";
import { TerrainKind } from "../../../map/terrain";
import { BuildingState } from "../../session/protocol";
import type { RingTile, SettlementView } from "../../state/settlement";
import { GROWING } from "./peopleSamples";
import { type SlotFigures, type TileDetails, type TileView, slotOf } from "../../state/tileDetails";
import { DISTRICT_OPTIONS, DISTRICT_TERMS, FIGURES, HILLS, PLOT, YOU, building } from "../tile/tileSamples";

/** A settlement for the stories, as the UI kit's Settlement dock board draws it. */

/** A tile with its slot read as the game reads it. */
export const viewOf = (details: TileDetails, figures: SlotFigures = {}): TileView => ({
  details,
  slot: slotOf(details, YOU.nation),
  figures,
});

const NEXT_DISTRICT = {
  settlement: 0,
  terms: { cost: DISTRICT_TERMS.cost, turns: DISTRICT_TERMS.turns },
  refusal: null,
  housing: DISTRICT_TERMS.housing,
};

export const SEAT: TileDetails = {
  ...PLOT,
  coords: { col: 16, row: 10 },
  elevation: 338,
  settlement: { id: 0, name: "Landfall", stage: SettlementStage.Capital },
  ground: { settlement: 0, name: "Landfall", as: "seat" },
};
export const HOLDING: SlotFigures = {
  holding: { ...GROWING, own: { electricity: -2 }, dark: false, nextDistrict: NEXT_DISTRICT },
};

export const DISTRICT: TileDetails = {
  ...PLOT,
  district: { works: null },
  ground: { settlement: 0, name: "Landfall", as: "district" },
};
/** The nation's own land next to the settlement, with room for a district. */
export const LAND: TileDetails = { ...PLOT, districtOffer: NEXT_DISTRICT };

const around: [number, number, TileDetails, SlotFigures?][] = [
  [17, 9, HILLS, FIGURES],
  [17, 10, DISTRICT, { options: DISTRICT_OPTIONS }],
  [17, 11, { ...PLOT, terrain: TerrainKind.ShallowWater, terrainName: "Shallow water", ground: null }],
  [16, 11, LAND, { district: DISTRICT_TERMS }],
  [
    15,
    10,
    {
      ...DISTRICT,
      building: building("workshop", "Workshop", 0, {
        id: 2,
        state: BuildingState.UnderConstruction,
        turnsLeft: 2,
        turnsTotal: 3,
      }),
    },
    { endsTurn: 13, upgrade: { cost: {}, turns: 3, output: { credits: 12 }, upkeep: { metals: 2 }, power: -2 } },
  ],
  [
    16,
    9,
    { ...DISTRICT, building: building("solar_plant", "Solar power plant", 1, { id: 1 }) },
    {
      upkeep: { credits: 2 },
      power: 3,
      switched: { from: 2, to: -1 },
      upgrade: {
        cost: { credits: 700, metals: 350 },
        turns: 5,
        upkeep: { credits: 4 },
        power: 6,
        grid: { from: 2, to: 5 },
      },
    },
  ],
];

/** The capital and its six tiles: a mine, a solar plant, a workshop going up, a free district, land and water. */
export const RING: RingTile[] = [
  { ...viewOf({ ...SEAT, index: 0 }, HOLDING), edge: null },
  ...around.map(([col, row, details, figures], edge) => ({
    ...viewOf({ ...details, coords: { col, row }, index: edge + 1 }, figures),
    edge,
  })),
];

export const LANDFALL: SettlementView = {
  ...GROWING,
  id: 0,
  name: "Landfall",
  stage: SettlementStage.Capital,
  tile: 0,
  ring: RING,
  districts: { total: 3, free: 1, underWay: 0, most: 4 },
  dark: false,
  balance: {
    resources: ["credits", "water", "food", "electricity", "metals"],
    rows: [
      {
        building: 0,
        name: "Mine",
        at: { col: 17, row: 9 },
        note: null,
        changes: { credits: -3, electricity: -2, metals: 8 },
      },
      {
        building: 1,
        name: "Solar power plant",
        at: { col: 16, row: 9 },
        note: null,
        changes: { credits: -2, electricity: 3 },
      },
      { building: 2, name: "Workshop", at: { col: 15, row: 10 }, note: "being built", changes: {} },
      { building: null, name: "Its people", at: null, note: null, changes: GROWING.people.changes },
      { building: null, name: "Landfall itself", at: null, note: null, changes: { electricity: -2 } },
    ],
    total: { credits: 4, water: -2, food: -4, electricity: -1, metals: 8 },
  },
};
