import { unitTypeName } from "../../map/entities";
import type { Point } from "../../map/hexLayout";
import type { RaidRoute } from "../../map/raidRoutes";
import { ownerColor } from "../nations";
import type { Resource } from "../resources";
import type { Bearing, Consequence, ProjectionMeta, RaidMeta, ResourceAmounts } from "../session/protocol";
import { buildingName } from "./tileDetails";
import type { WorldState } from "./worldState";

/**
 * What raiders are up to, laid out for the player. Whom they raid, when and with what is the simulation's to say, and
 * so is how much of it the player knows: here, it is only put where it shows.
 */

const DIAGONAL = Math.SQRT1_2;
/** A step towards each side: east, then south. */
const STEPS: Record<Bearing, Point> = {
  north: { x: 0, y: -1 },
  "north-east": { x: DIAGONAL, y: -DIAGONAL },
  east: { x: 1, y: 0 },
  "south-east": { x: DIAGONAL, y: DIAGONAL },
  south: { x: 0, y: 1 },
  "south-west": { x: -DIAGONAL, y: DIAGONAL },
  west: { x: -1, y: 0 },
  "north-west": { x: -DIAGONAL, y: -DIAGONAL },
};

/** "Sets out in 3 turns": when a raid leaves its lair. */
export const departureText = (setsOutIn: number): string => {
  switch (setsOutIn) {
    case 0:
      return "On its way";
    case 1:
      return "Sets out next turn";
    default:
      return `Sets out in ${setsOutIn} turns`;
  }
};

/** The raids the viewer was told of. */
const raidsOn = (meta: ProjectionMeta | null): readonly RaidMeta[] =>
  meta?.nations.find(({ id }) => id === meta.viewer)?.raids ?? [];

/** One list while there are none, for the map not to be drawn again for a new empty one. */
const NO_ROUTES: readonly RaidRoute[] = [];

/** The raids on the viewer, for the map to draw where each comes from. */
export const raidRoutesOf = (meta: ProjectionMeta | null): readonly RaidRoute[] => {
  const raids = raidsOn(meta);
  return meta === null || raids.length === 0
    ? NO_ROUTES
    : raids.map(({ from, target, side, setsOutIn, lair }) => ({
        target,
        from: lair,
        side: STEPS[side],
        color: ownerColor(meta.nations, from),
        label: departureText(setsOutIn),
        // as pressing as the alert that tells of it
        tone: setsOutIn === 0 ? "danger" : "warning",
      }));
};

/** Something whoever clears a lair finds there, once: so much of it was `stolen`, and there is no room for `lost`. */
export type FoundView = { resource: Resource; amount: number; stolen: number; lost: number };

/** A lair of raiders', as its card tells of it. */
export type LairView = {
  tile: number;
  name: string;
  level: number;
  /** How many levels there are. */
  levels: number;
  color: number;
  /** How many raiders it sends at once, at most. */
  sends: number;
  finds: readonly FoundView[];
  /** What goes on there, `null` while it is out of sight. */
  seen: {
    strength: number;
    keeps: number;
    /** The turns before it rises a level, `null` when it does not. */
    risesIn: number | null;
    guards: readonly { name: string; count: number }[];
  } | null;
};

const foundOf = (finds: readonly Consequence[], loot: ResourceAmounts): FoundView[] =>
  finds.flatMap((found): FoundView[] => {
    switch (found.type) {
      case "gain": {
        const { resource, amount, lost } = found;
        return [{ resource, amount: amount + lost, stolen: loot[resource] ?? 0, lost }];
      }
      case "research":
        return [{ resource: "research", amount: found.points + found.lost, stolen: 0, lost: found.lost }];
      default:
        return [];
    }
  });

/** The raiders' lair on a tile, as far as the viewer knows: `null` for any other tile. */
export const lairOn = (world: WorldState, tile: number): LairView | null => {
  const { meta } = world;
  const lair = meta.lairs.find(({ building }) => world.buildings.get(building)?.tile === tile);
  const building = lair && world.buildings.get(lair.building);
  if (!building) {
    return null;
  }
  const { seen } = lair;
  return {
    tile,
    name: buildingName(building.type),
    level: building.level,
    levels: building.levels,
    color: ownerColor(meta.nations, building.owner),
    sends: lair.sends,
    finds: foundOf(lair.finds, seen?.loot ?? {}),
    seen: seen && {
      strength: seen.strength,
      keeps: seen.keeps,
      risesIn: seen.risesIn,
      guards: Object.entries(seen.guards).map(([template, count]) => ({
        name: unitTypeName(meta.unitTemplates.find(({ id }) => id === template)?.type ?? null),
        count: count ?? 0,
      })),
    },
  };
};
