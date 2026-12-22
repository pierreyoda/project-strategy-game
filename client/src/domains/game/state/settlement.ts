import type { SettlementStage } from "../../map/entities";
import type { OffsetCoords } from "../../map/hexMap";
import { RESOURCES, type Resource } from "../resources";
import { BuildingState, type ResourceChanges } from "../session/protocol";
import { gridOf } from "./grid";
import { type TileView, buildingName, neighborsOf, tileViewOf } from "./tileDetails";
import type { WorldState } from "./worldState";

/** One of a settlement's seven tiles. */
export type RingTile = TileView & {
  /** The edge of the settlement's own tile it lies across, as `neighborAcross` numbers them; `null` for that tile. */
  edge: number | null;
};

/** What one of the settlement's makes and takes next turn: a building of its own, or itself. */
export type BalanceRow = {
  /** The building's ID, `null` for the settlement itself. */
  building: number | null;
  name: string;
  /** Where a building stands: a settlement often has several of a kind. */
  at: OffsetCoords | null;
  /** Why a building changes nothing, or no more than its electricity. */
  note: "being built" | "switched off" | "without electricity" | null;
  changes: ResourceChanges;
};

/** What a settlement comes to each turn, building by building. */
export type SettlementBalance = {
  /** The resources any row changes, in the toolbar's order. */
  resources: Resource[];
  rows: BalanceRow[];
  total: ResourceChanges;
};

/** One of the viewer's settlements, as the settlement dock shows it. */
export type SettlementView = {
  id: number;
  name: string;
  stage: SettlementStage;
  /** Row-major index of the tile it stands on. */
  tile: number;
  /** Its own tile, then those around it clockwise from the north-east. A tile beyond a pole is left out. */
  ring: RingTile[];
  districts: {
    /** Laid out or being laid out. */
    total: number;
    /** Laid out, with nothing on them. */
    free: number;
    underWay: number;
  };
  /** Whether it goes without electricity next turn. */
  dark: boolean;
  balance: SettlementBalance;
};

/**
 * The tiles of the settlement standing on a tile: that one, and those around it. Next to the seam where the
 * map wraps around, they are on both of its sides.
 */
export const ringTilesOf = (world: WorldState, tile: number): { tile: number; edge: number | null }[] => [
  { tile, edge: null },
  ...neighborsOf(world, tile).flatMap((next, edge) => (next === null ? [] : [{ tile: next, edge }])),
];

const balanceRowsOf = (
  world: WorldState,
  name: string,
  { own, buildings }: { own: ResourceChanges; buildings: { id: number; changes: ResourceChanges }[] },
): BalanceRow[] => {
  const { short } = gridOf(world.meta, world.meta.viewer);
  const noteOf = (id: number): BalanceRow["note"] => {
    const state = world.buildings.get(id)?.state ?? 0;
    if ((state & BuildingState.UnderConstruction) !== 0) {
      return "being built";
    }
    if ((state & BuildingState.SwitchedOff) !== 0) {
      return "switched off";
    }
    return short.includes(id) ? "without electricity" : null;
  };
  const rows = buildings.map(({ id, changes }): BalanceRow => {
    const building = world.buildings.get(id);
    return {
      building: id,
      name: buildingName(building?.type ?? null),
      at: building ? { col: building.tile % world.columns, row: Math.floor(building.tile / world.columns) } : null,
      note: noteOf(id),
      changes,
    };
  });
  return [...rows, { building: null, name: `${name} itself`, at: null, note: null, changes: own }];
};

/** Add rows up: figures the simulation forecast, only laid out here. */
const addUp = (rows: BalanceRow[]): SettlementBalance => {
  const resources = RESOURCES.filter((resource) => rows.some(({ changes }) => (changes[resource] ?? 0) !== 0));
  return {
    resources,
    rows,
    total: Object.fromEntries(
      resources.map((resource) => [resource, rows.reduce((sum, { changes }) => sum + (changes[resource] ?? 0), 0)]),
    ),
  };
};

/**
 * Gather what the dock shows of a settlement, `null` for one that is not the viewer's (any more).
 *
 * Two settlements close enough share tiles: both rings show them, but a district or a building counts for
 * the one the simulation says it belongs to.
 */
export const settlementViewOf = (world: WorldState, id: number): SettlementView | null => {
  const settlement = world.settlements.get(id);
  const meta = world.meta.settlements.find((known) => known.id === id);
  if (!settlement || !meta?.holdings) {
    return null;
  }
  const { districts, own, buildings } = meta.holdings;
  const built = new Set([...world.buildings.values()].map(({ tile }) => tile));
  const laidOut = districts.filter(({ turnsLeft }) => turnsLeft === 0);
  return {
    id,
    name: meta.name,
    stage: settlement.stage as SettlementStage,
    tile: settlement.tile,
    ring: ringTilesOf(world, settlement.tile).map(({ tile, edge }) => ({
      ...tileViewOf(world, tile, world.meta.viewer),
      edge,
    })),
    districts: {
      total: districts.length,
      free: laidOut.filter(({ tile }) => !built.has(tile)).length,
      underWay: districts.length - laidOut.length,
    },
    dark: gridOf(world.meta, world.meta.viewer).dark.includes(id),
    balance: addUp(balanceRowsOf(world, meta.name, { own, buildings })),
  };
};
