import type { OffsetCoords } from "../../map/hexMap";
import { type BuildingLevelMeta, BuildingState, type GridMeta, type ProjectionMeta } from "../session/protocol";
import { levelsIn, ownerOf } from "./figures";
import { cutOffOf } from "./outposts";
import type { BuildingView, WorldState } from "./worldState";

/** Nothing made and nothing asked for: before a game, and for a viewer that is not a nation. */
export const NO_GRID: GridMeta = { supply: 0, demand: 0, settlements: 0, coming: 0, short: [], dark: [] };

/** The viewer's electricity, as core forecasts it. */
export const gridOf = (meta: ProjectionMeta | null, viewer: number): GridMeta =>
  meta?.nations.find(({ id }) => id === viewer)?.grid ?? NO_GRID;

/** What is left once everything is served, or what is missing when negative. */
export const balanceOf = ({ supply, demand }: GridMeta): number => supply - demand;

/** The electricity a building makes each turn at a level, or draws when negative: whole units, as core has them. */
export const powerOf = (level: BuildingLevelMeta | undefined): number =>
  Math.round(level?.production.electricity ?? 0) - Math.round(level?.maintenance.electricity ?? 0);

/**
 * What an order does to the balance, all else being equal: sums over what core says, for the player to
 * know before ordering. Whether the turn can end stays core's to judge.
 */
export type GridEffect = {
  /** The balance as it is, the one the toolbar shows. */
  from: number;
  to: number;
};

/**
 * Works changing what a building makes or draws by `change`: the balance once they are finished, and those
 * already under way with them. `undefined` when they change nothing.
 */
export const effectOfWorks = (grid: GridMeta, change: number): GridEffect | undefined =>
  change === 0 ? undefined : { from: balanceOf(grid), to: balanceOf(grid) + grid.coming + change };

/** Switching a building that makes or draws `power` on, or off, which it does at once. */
export const effectOfSwitch = (grid: GridMeta, power: number, on: boolean): GridEffect | undefined =>
  power === 0 ? undefined : { from: balanceOf(grid), to: balanceOf(grid) + (on ? power : -power) };

/** A building of the viewer's that makes or draws electricity, as the grid panel lists it. */
export type GridBuilding = {
  id: number;
  /** Row-major tile index. */
  tile: number;
  coords: OffsetCoords;
  /** Its template's type, for its name. */
  type: string | null;
  level: number;
  /** What it makes each turn, or draws when negative: switched on. */
  power: number;
  /** The people it houses, switched on. */
  housing: number;
  on: boolean;
  /** Whether it goes without next turn: there is not enough left for it. */
  short: boolean;
  /** Whether it is out of supply: then it neither makes nor draws any, on or off. */
  cutOff: boolean;
};

/** The level a building works at, as the settlement it belongs to has it. */
const levelOf = (world: WorldState, { id, template, level }: BuildingView): BuildingLevelMeta | undefined => {
  const definition = world.meta.buildingTemplates.find((known) => known.id === template);
  return definition && levelsIn(ownerOf(world, id), definition)[level - 1];
};

/**
 * The viewer's buildings on the grid, in the order core settles them: the plants, then what draws on them,
 * the first built first. One still being built is not on it yet.
 */
export const gridBuildingsOf = (world: WorldState): GridBuilding[] => {
  const { viewer } = world.meta;
  const { short } = gridOf(world.meta, viewer);
  const cutOff = cutOffOf(world.meta);
  const buildings = [...world.buildings.values()]
    .filter(({ owner }) => owner === viewer)
    .map((building) => ({ building, level: levelOf(world, building) }))
    .map(({ building, level }) => ({
      id: building.id,
      tile: building.tile,
      coords: { col: building.tile % world.columns, row: Math.floor(building.tile / world.columns) },
      type: building.type,
      level: building.level,
      power: powerOf(level),
      housing: level?.housing ?? 0,
      on: (building.state & BuildingState.SwitchedOff) === 0,
      short: short.includes(building.id),
      cutOff: cutOff.has(building.id),
    }))
    .sort((first, second) => first.id - second.id);
  return [...buildings.filter(({ power }) => power > 0), ...buildings.filter(({ power }) => power < 0)];
};
