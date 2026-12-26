import type { EntityStrength } from "../../map/entities";
import { neighborAcross } from "../../map/hexLayout";
import type { HexMapData, OffsetCoords } from "../../map/hexMap";
import { TerrainKind, isExplored } from "../../map/terrain";
import { RESOURCES, type Resource } from "../resources";
import {
  type BuildingsBuffers,
  type DepositsBuffers,
  HALF_POINTS,
  NO_NATION,
  NO_TURNS_LEFT,
  TileFlags,
  type ProjectionMeta,
  type SettlementStage,
  UNKNOWN_BUILDING_KIND,
  UNKNOWN_UNIT_KIND,
  type UnitsBuffers,
  type WorldDeltaData,
  type WorldProjection,
  type WorldSnapshotData,
} from "../session/protocol";

export type UnitView = {
  id: number;
  /** Row-major tile index. */
  tile: number;
  owner: number;
  /** Its companies, by state. The simulation's figures: a rival's as much as the viewer's. */
  strength: EntityStrength;
  /** Its template's type (`infantry_division`...), `null` for one the simulation could not name. */
  type: string | null;
  /** Movement points per turn, and those left this turn - with a half, on or off a road. The simulation's figures. */
  movement: number;
  movementLeft: number;
  sight: number;
  /** The turns it has gone without supply. Always 0 for a rival's, which is its own to know. */
  turnsUnsupplied: number;
};

export type SettlementView = {
  id: number;
  tile: number;
  owner: number;
  /** How far it has grown, which is what the map draws it as. The simulation's call, never ours. */
  stage: SettlementStage;
};

export type BuildingView = {
  id: number;
  tile: number;
  owner: number;
  /** Its template's ID, what an order names it by; `null` for one the simulation could not name. */
  template: string | null;
  /** Its template's type (`mine`, `solar_plant`...), `null` for one the simulation could not name. */
  type: string | null;
  /** How far it has been upgraded: 0 while it is first being built. The simulation's call. */
  level: number;
  /**
   * What its template draws it with: the level it works at, or for one still being built the level it
   * will be. `null` for a building the simulation could not name.
   */
  sprite: string | null;
  /** How many levels its template has, 0 for an unknown one. */
  levels: number;
  /** `BuildingState` bits. */
  state: number;
  /** Turns its works have left, and take in all: zero without works, and for a rival's. */
  turnsLeft: number;
  turnsTotal: number;
};

export type DepositView = {
  id: number;
  tile: number;
  /** What it holds, `null` for a deposit the simulation could not name. */
  resource: Resource | null;
  /** 1 to `DEPOSIT_LEVELS` as the simulation reads it from what is left, 0 once exhausted. */
  level: number;
  /** The stock left, 0 for a deposit that springs back instead. */
  quantity: number;
  /** What it recharges per turn, 0 for a stock. */
  recharge: number;
  /** Turns its stock lasts at the rate it is drawn from, `null` while nothing draws on it. */
  turnsLeft: number | null;
};

/**
 * What the client holds of the world: a *projection*, never the truth.
 *
 * The simulation owns the state; this is the latest thing it agreed to show the viewing nation.
 * Nothing here is ever computed from a game rule - the moment it is, there are two simulations.
 */
export type WorldState = {
  meta: ProjectionMeta;
  columns: number;
  rows: number;
  /** `TerrainKind` values, for the whole map. */
  terrain: Uint8Array;
  /** `Vegetation` values, for the whole map, `UNKNOWN_VEGETATION` where never explored. */
  vegetation: Uint8Array;
  /** In meters, zeroed on tiles the viewer has never explored. */
  elevations: Int16Array;
  /** `TileVisibility` values. */
  visibility: Uint8Array;
  tileOwner: Uint16Array;
  /** Spheres of influence, as far as the viewer knows them. */
  tileSphere: Uint16Array;
  tileFlags: Uint8Array;
  /** The streets drawn on each tile, see `HexMapData`. Cosmetic, and the client's own: no rule reads them. */
  roadMasks: Uint8Array;
  units: Map<number, UnitView>;
  settlements: Map<number, SettlementView>;
  buildings: Map<number, BuildingView>;
  /** Every deposit the viewer has explored. None is ever removed: a deposit does not move. */
  deposits: Map<number, DepositView>;
};

export type AppliedProjection = {
  state: WorldState;
  /**
   * The tiles to redraw, or `null` when everything has to be.
   *
   * This is what a delta buys: moving one unit repaints two hexes instead of the map.
   */
  dirtyTiles: Uint32Array | null;
};

export const tileIndex = (state: Pick<WorldState, "columns">, { col, row }: OffsetCoords): number =>
  row * state.columns + col;

/** The edges of a hex, as `neighborAcross` numbers them. */
const EDGES = [0, 1, 2, 3, 4, 5];

/** The tiles next to one, by edge, `null` beyond the poles. */
export const neighborsOf = (world: Pick<WorldState, "columns" | "rows">, index: number): (number | null)[] => {
  const coords = { col: index % world.columns, row: Math.floor(index / world.columns) };
  return EDGES.map((edge) => {
    const next = neighborAcross(world, coords, edge);
    return next && tileIndex(world, next);
  });
};

/** What the streets are worked out from: what is known of the world, before them. */
type Unpaved = Omit<WorldState, "roadMasks">;

// Local streets are cosmetic. Only connect finished sites known to this viewer, and never over mountains.
const paved = (state: Unpaved, i: number) => {
  const flags = state.tileFlags[i];
  return (
    state.tileOwner[i] !== NO_NATION &&
    isExplored(state.terrain[i]) &&
    state.terrain[i] !== TerrainKind.Mountains &&
    ((flags & TileFlags.Settlement) !== 0 ||
      (flags & (TileFlags.District | TileFlags.DistrictWorks)) === TileFlags.District)
  );
};

/**
 * The edges a district tries for its street, in order. Of two that lead nearer its settlement, always side by
 * side, exactly one is even: taking it first has neighbors share a junction rather than each get its own.
 */
const STREET_EDGES = [0, 2, 4, 1, 3, 5];

/**
 * The streets of every settlement: a single one from each of its districts, to the next site on the shortest
 * way there. Linking all neighbors instead would make a grid of roundabouts out of a settlement that filled up.
 */
const streetsOf = (state: Unpaved): Uint8Array => {
  const masks = new Uint8Array(state.tileFlags.length);
  const reached = [...state.settlements.values()].map(({ tile }) => tile).filter((tile) => paved(state, tile));
  const steps = new Map(reached.map((tile) => [tile, 0]));
  // the list grows as it is gone through, nearest first
  for (const tile of reached) {
    const step = steps.get(tile)!;
    const neighbors = neighborsOf(state, tile).map((next) =>
      next !== null && state.tileOwner[next] === state.tileOwner[tile] ? next : null,
    );
    for (const next of neighbors) {
      if (next !== null && !steps.has(next) && paved(state, next)) {
        steps.set(next, step + 1);
        reached.push(next);
      }
    }
    const edge = STREET_EDGES.find((candidate) => {
      const next = neighbors[candidate];
      return next !== null && steps.get(next) === step - 1;
    });
    if (edge !== undefined) {
      masks[tile] |= 1 << edge;
      masks[neighbors[edge]!] |= 1 << ((edge + 3) % 6);
    }
  }
  return masks;
};

/** Bring the streets up to date in place, for the map drawn from them, and tell every tile to repaint. */
const refreshStreets = (state: WorldState, changed: Uint32Array): Uint32Array => {
  const dirty = new Set(changed);
  streetsOf(state).forEach((mask, tile) => {
    if (mask !== state.roadMasks[tile]) {
      state.roadMasks[tile] = mask;
      dirty.add(tile);
    }
  });
  return dirty.size === changed.length ? changed : Uint32Array.from(dirty).sort();
};

/** The view the existing map renderer takes, so it can draw a session's world unchanged. */
export const toHexMapData = (state: WorldState): HexMapData => ({
  columns: state.columns,
  rows: state.rows,
  elevations: state.elevations,
  terrain: state.terrain,
  vegetation: state.vegetation,
  roadMasks: state.roadMasks,
});

/** Fold a projection's units into a map of views, the kinds resolved against that projection's meta. */
const readUnits = (into: Map<number, UnitView>, buffers: UnitsBuffers, meta: ProjectionMeta) => {
  for (let index = 0; index < buffers.ids.length; index++) {
    const id = buffers.ids[index];
    const kind = buffers.kinds[index];
    const template = kind === UNKNOWN_UNIT_KIND ? undefined : meta.unitTemplates[kind];
    into.set(id, {
      id,
      tile: buffers.tiles[index],
      owner: buffers.owners[index],
      strength: {
        companies: buffers.companies[index],
        suppressed: buffers.suppressed[index],
        lost: buffers.lost[index],
      },
      type: template?.type ?? null,
      movement: template?.movement ?? 0,
      movementLeft: buffers.movementLeft[index] / HALF_POINTS,
      sight: template?.sight ?? 0,
      turnsUnsupplied: buffers.turnsUnsupplied[index],
    });
  }
};

/** Fold a projection's deposits into a map of views. */
const readDeposits = (into: Map<number, DepositView>, buffers: DepositsBuffers) => {
  for (let index = 0; index < buffers.ids.length; index++) {
    const id = buffers.ids[index];
    const turnsLeft = buffers.turnsLeft[index];
    into.set(id, {
      id,
      tile: buffers.tiles[index],
      resource: RESOURCES[buffers.resources[index]] ?? null,
      level: buffers.levels[index],
      quantity: buffers.quantities[index],
      recharge: buffers.recharges[index],
      turnsLeft: turnsLeft === NO_TURNS_LEFT ? null : turnsLeft,
    });
  }
};

/** Fold a projection's buildings into a map of views, the kinds resolved against that projection's meta. */
const readBuildings = (into: Map<number, BuildingView>, buffers: BuildingsBuffers, meta: ProjectionMeta) => {
  for (let index = 0; index < buffers.ids.length; index++) {
    const id = buffers.ids[index];
    const kind = buffers.kinds[index];
    const template = kind === UNKNOWN_BUILDING_KIND ? undefined : meta.buildingTemplates[kind];
    const level = buffers.levels[index];
    into.set(id, {
      id,
      tile: buffers.tiles[index],
      owner: buffers.owners[index],
      template: template?.id ?? null,
      type: template?.type ?? null,
      level,
      // level 0 is a building still going up: drawn as the level 1 it will be
      sprite: template?.levels[Math.max(level, 1) - 1]?.sprite ?? null,
      levels: template?.levels.length ?? 0,
      state: buffers.states[index],
      turnsLeft: buffers.turnsLeft[index],
      turnsTotal: buffers.turnsTotal[index],
    });
  }
};

const fromSnapshot = (snapshot: WorldSnapshotData): WorldState => {
  const units = new Map<number, UnitView>();
  readUnits(units, snapshot.units, snapshot.meta);
  const settlements = new Map<number, SettlementView>();
  for (let index = 0; index < snapshot.settlements.ids.length; index++) {
    const id = snapshot.settlements.ids[index];
    settlements.set(id, {
      id,
      tile: snapshot.settlements.tiles[index],
      owner: snapshot.settlements.owners[index],
      stage: snapshot.settlements.stages[index] as SettlementStage,
    });
  }
  const buildings = new Map<number, BuildingView>();
  readBuildings(buildings, snapshot.buildings, snapshot.meta);
  const deposits = new Map<number, DepositView>();
  readDeposits(deposits, snapshot.deposits);
  const state: Unpaved = {
    meta: snapshot.meta,
    columns: snapshot.columns,
    rows: snapshot.rows,
    terrain: snapshot.terrain,
    vegetation: snapshot.vegetation,
    elevations: snapshot.elevations,
    visibility: snapshot.visibility,
    tileOwner: snapshot.tileOwner,
    tileSphere: snapshot.tileSphere,
    tileFlags: snapshot.tileFlags,
    units,
    settlements,
    buildings,
    deposits,
  };
  return { ...state, roadMasks: streetsOf(state) };
};

const patch = (state: WorldState, delta: WorldDeltaData): WorldState => {
  // the tile arrays of a delta are parallel to its indices, not to the map
  for (let index = 0; index < delta.tileIndices.length; index++) {
    const tile = delta.tileIndices[index];
    state.terrain[tile] = delta.terrain[index];
    state.vegetation[tile] = delta.vegetation[index];
    state.elevations[tile] = delta.elevations[index];
    state.visibility[tile] = delta.visibility[index];
    state.tileOwner[tile] = delta.tileOwner[index];
    state.tileSphere[tile] = delta.tileSphere[index];
    state.tileFlags[tile] = delta.tileFlags[index];
  }

  for (const id of delta.unitsRemoved) {
    state.units.delete(id);
  }
  readUnits(state.units, delta.units, delta.meta);

  for (const id of delta.settlementsRemoved) {
    state.settlements.delete(id);
  }
  for (let index = 0; index < delta.settlements.ids.length; index++) {
    const id = delta.settlements.ids[index];
    state.settlements.set(id, {
      id,
      tile: delta.settlements.tiles[index],
      owner: delta.settlements.owners[index],
      stage: delta.settlements.stages[index] as SettlementStage,
    });
  }

  for (const id of delta.buildingsRemoved) {
    state.buildings.delete(id);
  }
  readBuildings(state.buildings, delta.buildings, delta.meta);
  readDeposits(state.deposits, delta.deposits);

  state.meta = delta.meta;
  return state;
};

/**
 * Fold a projection into what the client already holds.
 *
 * A full projection replaces everything; a delta patches the buffers in place and reports which
 * tiles moved. Which of the two arrives is the simulation's decision, so there is nothing to decide
 * here - only a delta that arrives with nothing to patch is a bug, and says so.
 */
export const applyProjection = (previous: WorldState | null, projection: WorldProjection): AppliedProjection => {
  if (projection.kind === "full") {
    return { state: fromSnapshot(projection.snapshot), dirtyTiles: null };
  }
  if (!previous) {
    throw new Error("a delta arrived before any snapshot: ask for a full projection first.");
  }
  const state = patch(previous, projection.delta);
  return { state, dirtyTiles: refreshStreets(state, projection.delta.tileIndices) };
};
