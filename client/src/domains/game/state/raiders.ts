import type { Point } from "../../map/hexLayout";
import type { RaidRoute } from "../../map/raidRoutes";
import { ownerColor } from "../nations";
import type { Bearing, ProjectionMeta, RaidMeta } from "../session/protocol";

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
