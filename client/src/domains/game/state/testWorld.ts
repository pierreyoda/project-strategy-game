import { TerrainKind } from "../../map/terrain";
import { Vegetation } from "../../map/vegetation";
import { RESOURCES } from "../resources";
import {
  type BuildingLevelMeta,
  type DistrictOffer,
  type GridMeta,
  type ProjectionMeta,
  type PeopleMeta,
  type ResourceAmounts,
  type SettlementHoldings,
  type SettlementLevelMeta,
  type SettlementMeta,
  SettlementStage,
  TileFlags,
  type WorldSnapshotData,
} from "../session/protocol";
import { NO_GRID } from "./grid";
import { type WorldState, applyProjection } from "./worldState";

/** Small worlds for the tests of what the panels are told, projected as a game's are. */

export const VIEWER = 0;
export const RIVAL = 1;
const NOBODY = 0xffff;

const level = (
  cost: ResourceAmounts,
  turns: number,
  production: ResourceAmounts,
  electricity?: number,
): BuildingLevelMeta => ({
  sprite: "",
  cost,
  turns,
  maintenance: electricity ? { credits: turns, electricity } : { credits: turns },
  production,
  housing: 0,
  outpost: null,
});

/** The templates' indices, as a test tile's building names them. */
export const MINE = 0;
export const PLANT = 1;

/** A mine that extracts metals and draws electricity, and a plant that extracts nothing and makes some. */
const meta: ProjectionMeta = {
  version: 1,
  turn: 5,
  viewer: VIEWER,
  activeNation: VIEWER,
  nations: [],
  settlements: [],
  buildingTemplates: [
    {
      id: "mine",
      type: "mine",
      deposit: "metals",
      levels: [level({ credits: 200 }, 3, { metals: 5 }, 1), level({ credits: 300 }, 4, { metals: 8 }, 3)],
    },
    { id: "plant", type: "plant", deposit: null, levels: [level({ metals: 50 }, 2, { electricity: 3 })] },
  ],
  unitTemplates: [{ type: "infantry", movement: 2, sight: 2, companies: 4 }],
};

/** A tile of a test's world, land in sight that nobody owns unless it says otherwise. */
export type TestTile = {
  terrain?: TerrainKind;
  owner?: number;
  /** `[resource, level]` of the deposit on it. */
  deposit?: [(typeof RESOURCES)[number], number];
  /** `[kind, level, state, turnsLeft, turnsTotal]` of the building on it. */
  building?: [number, number, number, number, number];
  district?: "laid out" | "under way";
  /** Whether a settlement of the owner's stands on it, numbered by its tile. */
  settlement?: boolean;
  /** Whether a unit of the owner's stands on it, able to move. */
  unit?: boolean;
};

const flagsOf = ({ deposit, district }: TestTile) =>
  (deposit ? TileFlags.Deposit : 0) |
  (district ? TileFlags.District : 0) |
  (district === "under way" ? TileFlags.DistrictWorks : 0);

/** A foothold, and the colony it can be raised to. */
export const FOOTHOLD: SettlementLevelMeta = {
  stage: SettlementStage.Foothold,
  people: 0,
  cost: {},
  turns: 1,
  housing: 1500,
  districts: 2,
  electricity: 1,
};
export const COLONY: SettlementLevelMeta = {
  stage: SettlementStage.Colony,
  people: 1000,
  cost: { credits: 300 },
  turns: 4,
  housing: 3000,
  districts: 4,
  electricity: 3,
};

/** Nobody, unless told otherwise. */
export const peopleOf = (overrides: Partial<PeopleMeta> = {}): PeopleMeta => ({
  count: 0,
  change: 0,
  wants: [],
  starving: false,
  housing: { level: FOOTHOLD.housing, districts: 0, buildings: 0 },
  meals: {},
  changes: {},
  ...overrides,
});

/** What a foothold with nothing around it and nobody in it holds, unless told otherwise. */
export const holdingsOf = (overrides: Partial<SettlementHoldings> = {}): SettlementHoldings => ({
  level: FOOTHOLD,
  nextLevel: COLONY,
  turnsLeft: 0,
  turnsTotal: 0,
  people: peopleOf(),
  districts: [],
  own: { electricity: -1 },
  buildings: [],
  ...overrides,
});

/** What the viewer is told of its own nation and settlements. */
export type TestViewer = {
  districtOffers?: DistrictOffer[];
  grid?: GridMeta;
  settlements?: SettlementMeta[];
};

/**
 * What the simulation sends of a world of the given tiles, `columns` to a row, every one of them in sight.
 * Units, buildings and deposits are numbered in the order of their tiles, and settlements by their tile's
 * index.
 */
export const snapshotOf = (
  columns: number,
  { districtOffers = [], grid = NO_GRID, settlements = [] }: TestViewer,
  tiles: readonly TestTile[],
): WorldSnapshotData => {
  const posted = tiles.flatMap((tile, index) => (tile.unit ? [{ index, owner: tile.owner ?? NOBODY }] : []));
  const settled = tiles.flatMap((tile, index) => (tile.settlement ? [{ index, owner: tile.owner ?? NOBODY }] : []));
  const built = tiles.flatMap((tile, index) => (tile.building ? [{ index, row: tile.building }] : []));
  const mined = tiles.flatMap((tile, index) => (tile.deposit ? [{ index, row: tile.deposit }] : []));
  return {
    meta: {
      ...meta,
      nations: [{ id: VIEWER, name: "Viewer", resources: [], districtOffers, grid }],
      settlements,
    },
    columns,
    rows: tiles.length / columns,
    terrain: new Uint8Array(tiles.map(({ terrain = TerrainKind.Flat }) => terrain)),
    vegetation: new Uint8Array(tiles.length).fill(Vegetation.None),
    elevations: new Int16Array(tiles.length),
    visibility: new Uint8Array(tiles.length).fill(2),
    tileOwner: new Uint16Array(tiles.map(({ owner = NOBODY }) => owner)),
    tileSphere: new Uint16Array(tiles.length).fill(NOBODY),
    tileFlags: new Uint8Array(tiles.map(flagsOf)),
    units: {
      ids: new Uint32Array(posted.map((_, id) => id)),
      tiles: new Uint32Array(posted.map(({ index }) => index)),
      owners: new Uint16Array(posted.map(({ owner }) => owner)),
      companies: new Uint8Array(posted.length).fill(4),
      suppressed: new Uint8Array(posted.length),
      lost: new Uint8Array(posted.length),
      kinds: new Uint8Array(posted.length),
      movementLeft: new Uint8Array(posted.length).fill(2),
    },
    settlements: {
      ids: new Uint32Array(settled.map(({ index }) => index)),
      tiles: new Uint32Array(settled.map(({ index }) => index)),
      owners: new Uint16Array(settled.map(({ owner }) => owner)),
      stages: new Uint8Array(settled.length),
    },
    buildings: {
      ids: new Uint32Array(built.map((_, id) => id)),
      tiles: new Uint32Array(built.map(({ index }) => index)),
      owners: new Uint16Array(built.map(({ index }) => tiles[index].owner ?? NOBODY)),
      kinds: new Uint8Array(built.map(({ row: [kind] }) => kind)),
      levels: new Uint8Array(built.map(({ row: [, buildingLevel] }) => buildingLevel)),
      states: new Uint8Array(built.map(({ row: [, , state] }) => state)),
      turnsLeft: new Uint16Array(built.map(({ row: [, , , turnsLeft] }) => turnsLeft)),
      turnsTotal: new Uint16Array(built.map(({ row: [, , , , turnsTotal] }) => turnsTotal)),
    },
    deposits: {
      ids: new Uint32Array(mined.map((_, id) => id)),
      tiles: new Uint32Array(mined.map(({ index }) => index)),
      resources: new Uint8Array(mined.map(({ row: [resource] }) => RESOURCES.indexOf(resource))),
      levels: new Uint8Array(mined.map(({ row: [, depositLevel] }) => depositLevel)),
      quantities: new Uint16Array(mined.map(({ row: [, depositLevel] }) => depositLevel * 100)),
      recharges: new Uint16Array(mined.length),
      turnsLeft: new Uint16Array(mined.length).fill(0xffff),
    },
  };
};

/** The same world, as the client holds it. */
export const worldOf = (...world: Parameters<typeof snapshotOf>): WorldState =>
  applyProjection(null, { kind: "full", snapshot: snapshotOf(...world) }).state;
