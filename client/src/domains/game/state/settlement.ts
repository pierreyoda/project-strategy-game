import type { SettlementStage } from "../../map/entities";
import type { OffsetCoords } from "../../map/hexMap";
import { RESOURCES, type Resource } from "../resources";
import {
  BuildingState,
  type LastingMeta,
  type LeaderMeta,
  type ResourceChanges,
  type SettlementHoldings,
} from "../session/protocol";
import { type SettlementDivisions, divisionsOf } from "./divisions";
import { gridOf } from "./grid";
import { lastingOn } from "./events";
import { type Inhabited, inhabitedOf } from "./people";
import { cutOffOf } from "./outposts";
import { DISTRICT_REACH, type PlacedTile, districtOffersOf, ringTilesOf, ringsOf } from "./rings";
import { type TileView, buildingName, isCapital, tileViewOf } from "./tileDetails";
import type { WorldState } from "./worldState";

/** One of a settlement's tiles, and where it is from the settlement's own. */
export type RingTile = TileView & Pick<PlacedTile, "at">;

/** What one of the settlement's makes and takes next turn: a building of its own, its people, or itself. */
export type BalanceRow = {
  /** The building's ID, `null` for the people and for the settlement itself. */
  building: number | null;
  name: string;
  /** Where a building stands: a settlement often has several of a kind. */
  at: OffsetCoords | null;
  /** Why a building changes nothing, or no more than its electricity. */
  note: "being built" | "switched off" | "cut off" | "without electricity" | null;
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
export type SettlementView = Inhabited & {
  id: number;
  name: string;
  stage: SettlementStage;
  /** Whether the nation rules from it. */
  capital: boolean;
  /** Row-major index of the tile it stands on. */
  tile: number;
  /** How many rings of tiles go with it: see `ringsOf`. */
  rings: number;
  /** Its own tile, then those around it, ring by ring: see `ringTilesOf`. */
  ring: RingTile[];
  districts: {
    /** Laid out or being laid out. */
    total: number;
    /** Laid out, with nothing on them. */
    free: number;
    underWay: number;
    /** The most its level and its people let it have, `null` when its land runs out before that. */
    most: number | null;
    /** The people it takes for one more, `null` when it takes its next level, or land it does not have. */
    moreAt: number | null;
  };
  /** Whether it goes without electricity next turn. */
  dark: boolean;
  balance: SettlementBalance;
  /** Who runs it, `null` in a scenario without any mayors. */
  mayor: LeaderMeta | null;
  /** What events left to move its figures for a while: its own first, then what they did all over its nation. */
  lasting: readonly LastingMeta[];
  /** What it raises, and can; `null` in a scenario where nobody raises any division. */
  divisions: SettlementDivisions | null;
};

const balanceRowsOf = (
  world: WorldState,
  name: string,
  { people, own, buildings }: Pick<SettlementHoldings, "people" | "own" | "buildings">,
): BalanceRow[] => {
  const { short } = gridOf(world.meta, world.meta.viewer);
  const cutOff = cutOffOf(world.meta);
  const noteOf = (id: number): BalanceRow["note"] => {
    const state = world.buildings.get(id)?.state ?? 0;
    if ((state & BuildingState.UnderConstruction) !== 0) {
      return "being built";
    }
    if ((state & BuildingState.SwitchedOff) !== 0) {
      return "switched off";
    }
    if (cutOff.has(id)) {
      return "cut off";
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
  const whole = (name: string, changes: ResourceChanges): BalanceRow => ({
    building: null,
    name,
    at: null,
    note: null,
    changes,
  });
  return [...rows, ...(people.count > 0 ? [whole("Its people", people.changes)] : []), whole(`${name} itself`, own)];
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
 * Two settlements close enough share tiles: the rings of both show them, but a district or a building counts for
 * the one the simulation says it belongs to.
 */
export const settlementViewOf = (world: WorldState, id: number): SettlementView | null => {
  const settlement = world.settlements.get(id);
  const meta = world.meta.settlements.find((known) => known.id === id);
  const inhabited = inhabitedOf(world.meta, id);
  if (!settlement || !meta?.holdings || !inhabited) {
    return null;
  }
  const { districts, mostDistricts, moreDistrictsAt } = meta.holdings;
  const built = new Set([...world.buildings.values()].map(({ tile }) => tile));
  const laidOut = districts.filter(({ turnsLeft }) => turnsLeft === 0);
  const rings = ringsOf(world, id);
  const ring = ringTilesOf(world, settlement.tile, rings).map(({ tile, at }) => ({
    ...tileViewOf(world, tile, world.meta.viewer),
    at,
  }));
  // the last ring opened, what is left of it is all the land there is
  const offer = districtOffersOf(world).find(({ settlement }) => settlement === id);
  const room = offer && offer.rings < DISTRICT_REACH ? Infinity : (offer?.sites.length ?? 0);
  const landLasts = districts.length + room >= mostDistricts;
  return {
    ...inhabited,
    id,
    name: meta.name,
    stage: settlement.stage as SettlementStage,
    capital: isCapital(world, id),
    tile: settlement.tile,
    rings,
    ring,
    districts: {
      total: districts.length,
      free: laidOut.filter(({ tile }) => !built.has(tile)).length,
      underWay: districts.length - laidOut.length,
      most: landLasts ? mostDistricts : null,
      moreAt: landLasts ? moreDistrictsAt : null,
    },
    dark: gridOf(world.meta, world.meta.viewer).dark.includes(id),
    balance: addUp(balanceRowsOf(world, meta.name, meta.holdings)),
    mayor: meta.holdings.mayor,
    lasting: lastingOn(world.meta, id),
    divisions: divisionsOf(world.meta, id),
  };
};
