import { unitTypeName } from "../../map/entities";
import type { Point } from "../../map/hexLayout";
import type { RaidRoute } from "../../map/raidRoutes";
import { nationName, ownerColor } from "../nations";
import type { Resource } from "../resources";
import type { Bearing, Consequence, GameEvent, ProjectionMeta, RaidMeta, ResourceAmounts } from "../session/protocol";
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

/** For how many turns raiders still leave the viewer alone, this one included; `null` for anyone without a truce. */
export const truceWith = (meta: ProjectionMeta, nation: number): number | null =>
  meta.nations.find(({ id }) => id === meta.viewer)?.truces[nation] ?? null;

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
  /** For how many turns its raiders still leave the viewer alone, unless it is cleared; `null` without a truce. */
  truce: number | null;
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
    truce: truceWith(meta, building.owner),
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

/** What raiders made of a settlement of the viewer's, for the player to be told as the turn starts. */
export type SackReport = {
  settlement: number;
  tile: number;
  name: string;
  /** What the raiders are called, and their color. */
  by: string;
  color: number;
  /** How many of its people left. */
  left: number;
  stolen: ResourceAmounts;
  /** What the buildings that are gone were. */
  razed: readonly string[];
  /** Where they came from, `null` while nobody knows. */
  lair: { tile: number; name: string } | null;
};

/** What an event tells of it, if it does. To be read before the projection that goes with it is applied. */
export const sackOf = (world: WorldState, event: GameEvent): SackReport | null => {
  const { meta } = world;
  if (event.type !== "settlementSacked" || event.nation !== meta.viewer) {
    return null;
  }
  const { from, settlement, tile, stolen, left, razed } = event;
  // the raid is over with the sack: only the world before it says where it came from
  const raids = raidsOn(meta).filter((raid) => raid.from === from);
  const lair = (raids.find(({ target }) => target === tile) ?? raids.at(0))?.lair ?? null;
  const building = [...world.buildings.values()].find((standing) => standing.tile === lair);
  return {
    settlement,
    tile,
    name: meta.settlements.find(({ id }) => id === settlement)?.name ?? "Settlement",
    by: nationName(meta.nations, from),
    color: ownerColor(meta.nations, from),
    left,
    stolen,
    razed: razed.map((template) =>
      buildingName(meta.buildingTemplates.find(({ id }) => id === template)?.type ?? null),
    ),
    lair: lair === null || !building ? null : { tile: lair, name: buildingName(building.type) },
  };
};
