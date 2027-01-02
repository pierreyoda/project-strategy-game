import { SettlementStage } from "../../../map/entities";
import { TerrainKind } from "../../../map/terrain";
import { RESOURCES, isStored } from "../../resources";
import { BuildingState, type LeaderMeta } from "../../session/protocol";
import { ringTilesOf } from "../../state/rings";
import type { RingTile, SettlementView } from "../../state/settlement";
import { ABLE } from "./divisionSamples";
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
  sites: [],
  rings: 1,
  terms: { cost: DISTRICT_TERMS.cost, turns: DISTRICT_TERMS.turns },
  refusal: null,
  housing: DISTRICT_TERMS.housing,
};

export const SEAT: TileDetails = {
  ...PLOT,
  coords: { col: 16, row: 10 },
  elevation: 338,
  settlement: { id: 0, name: "Landfall", stage: SettlementStage.Colony, capital: true },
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

/** Good at something, and easy-going: two of the default scenario's traits. */
export const MAYOR: LeaderMeta = {
  number: 0,
  name: "Amara Okafor",
  gender: "woman",
  traits: [
    {
      id: "industrialist",
      name: "Industrialist",
      kind: "ability",
      effects: [{ figure: "production", of: "metals", percent: 20, units: 0 }],
    },
    {
      id: "bon_vivant",
      name: "Bon vivant",
      kind: "lifestyle",
      effects: [
        { figure: "meals", of: "water", percent: 10, units: 0 },
        { figure: "meals", of: "food", percent: 10, units: 0 },
        { figure: "growth", of: null, percent: 0, units: 2 },
      ],
    },
  ],
};
/** One with a flaw, and a trait that moves nearly everything. */
export const TASKMASTER: LeaderMeta = {
  number: 1,
  name: "Dimitri Vasquez",
  gender: "man",
  traits: [
    {
      id: "taskmaster",
      name: "Taskmaster",
      kind: "personality",
      effects: [
        ...RESOURCES.filter(isStored).map((of) => ({
          figure: "production" as const,
          of,
          percent: 15,
          units: 0,
        })),
        { figure: "growth", of: null, percent: 0, units: -1 },
      ],
    },
    {
      id: "procrastinator",
      name: "Procrastinator",
      kind: "personality",
      effects: (["buildings", "districts", "levels"] as const).map((of) => ({
        figure: "turns" as const,
        of,
        percent: 0,
        units: 1,
      })),
    },
  ],
};

/** Where the tiles of both rings are from the settlement's. */
const PLACES = ringTilesOf({ columns: 40, rows: 20 }, 416, 2);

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
  { ...viewOf({ ...SEAT, index: 0 }, HOLDING), at: PLACES[0].at },
  ...around.map(([col, row, details, figures], index) => ({
    ...viewOf({ ...details, coords: { col, row }, index: index + 1 }, figures),
    at: PLACES[index + 1].at,
  })),
];

export const LANDFALL: SettlementView = {
  ...GROWING,
  id: 0,
  name: "Landfall",
  stage: SettlementStage.Colony,
  capital: true,
  tile: 0,
  rings: 1,
  ring: RING,
  districts: { total: 3, free: 1, underWay: 0, most: 4, moreAt: 2500 },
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
  mayor: MAYOR,
  lasting: [],
  divisions: ABLE,
};

const built = (id: number, type: string, name: string, level: number): TileDetails => ({
  ...DISTRICT,
  building: building(type, name, level, { id }),
});
/** Nobody's land, which a district would claim. */
const FURTHER: TileDetails = { ...LAND, owner: null, ground: null };

/** A town whose first ring is full, the lake aside: its districts go on to the second. */
export const TOWN: SettlementView = {
  ...LANDFALL,
  stage: SettlementStage.Town,
  rings: 2,
  ring: [
    [{ ...SEAT, settlement: { id: 0, name: "Landfall", stage: SettlementStage.Town, capital: true } }, HOLDING],
    [HILLS, FIGURES],
    [built(3, "farm", "Farm", 2), FIGURES],
    [{ ...PLOT, terrain: TerrainKind.ShallowWater, terrainName: "Shallow water", ground: null }],
    [built(4, "habitat", "Habitat", 1), FIGURES],
    [built(5, "workshop", "Workshop", 3), FIGURES],
    [built(1, "solar_plant", "Solar power plant", 1), FIGURES],
    [FURTHER, { district: DISTRICT_TERMS }],
    [DISTRICT, { options: DISTRICT_OPTIONS }],
    [{ ...DISTRICT, district: { works: { turnsLeft: 2, turnsTotal: 4 } } }, { endsTurn: 43 }],
    [{ ...PLOT, terrain: TerrainKind.ShallowWater, terrainName: "Shallow water", owner: null, ground: null }],
    [{ ...PLOT, terrain: TerrainKind.DeepWater, terrainName: "Deep water", owner: null, ground: null }],
    [FURTHER, { district: DISTRICT_TERMS }],
    [FURTHER, { district: DISTRICT_TERMS }],
    [built(6, "recycling_plant", "Recycling plant", 2), { ...FIGURES, short: true }],
    [{ ...FURTHER, terrain: TerrainKind.Hills, terrainName: "Hills" }, { district: DISTRICT_TERMS }],
    [FURTHER, { district: DISTRICT_TERMS }],
    [{ ...FURTHER, terrain: null, terrainName: "Unexplored", districtOffer: null }],
    [FURTHER, { district: DISTRICT_TERMS }],
  ].map(([details, figures], index) => ({
    ...viewOf({ ...(details as TileDetails), index }, figures as SlotFigures | undefined),
    at: PLACES[index].at,
  })),
  districts: { total: 8, free: 1, underWay: 1, most: 9, moreAt: 17000 },
};
