import type { DistrictOffer } from "../session/protocol";
import { type WorldState, neighborsOf } from "./worldState";

/** How far from a settlement its districts go, in tiles: like `districts::DISTRICT_REACH` in the `core` crate. */
export const DISTRICT_REACH = 2;

/** Where the middle of the tile across each edge is, in the width and the height of one, as `neighborsOf` lists them. */
const ACROSS: readonly [number, number][] = [
  [0.5, -0.75],
  [1, 0],
  [0.5, 0.75],
  [-0.5, 0.75],
  [-1, 0],
  [-0.5, -0.75],
];

/** A tile around another. */
export type PlacedTile = {
  tile: number;
  /** How many tiles away it is. */
  ring: number;
  /** Where its middle is from the other's, in the width and the height of a tile. */
  at: { x: number; y: number };
};

/**
 * A tile and the `rings` around it, each clockwise from the north-east. Next to the seam where the map wraps
 * around, they are on both of its sides; a tile beyond a pole is left out.
 */
export const ringTilesOf = (world: Pick<WorldState, "columns" | "rows">, tile: number, rings: number): PlacedTile[] => {
  const placed: PlacedTile[] = [{ tile, ring: 0, at: { x: 0, y: 0 } }];
  const place = (next: number | null, ring: number, ...steps: (readonly [number, number])[]) => {
    // on a map this narrow, going around it comes back to the same tiles
    if (next !== null && !placed.some((known) => known.tile === next)) {
      const at = { x: 0, y: 0 };
      for (const [x, y] of steps) {
        at.x += x;
        at.y += y;
      }
      placed.push({ tile: next, ring, at });
    }
  };
  const next = neighborsOf(world, tile);
  next.forEach((neighbor, edge) => place(neighbor, 1, ACROSS[edge]));
  if (rings >= 2) {
    const beyond = (from: number | null, edge: number) => (from === null ? null : neighborsOf(world, from)[edge]);
    next.forEach((neighbor, edge) => {
      place(beyond(neighbor, edge), 2, ACROSS[edge], ACROSS[edge]);
      // the one between two edges is past either: one of them may be beyond a pole
      const turn = (edge + 1) % ACROSS.length;
      place(beyond(neighbor, turn) ?? beyond(next[turn], edge), 2, ACROSS[edge], ACROSS[turn]);
    });
  }
  return placed;
};

/** What each of the viewer's settlements' next district asks, none for a viewer that is not a nation. */
export const districtOffersOf = ({ meta }: Pick<WorldState, "meta">): DistrictOffer[] =>
  meta.nations.find(({ id }) => id === meta.viewer)?.districtOffers ?? [];

/**
 * How many rings of tiles go with one of the viewer's settlements: the one next to it, and the one around that
 * as soon as it can grow there, or for as long as it has something there.
 */
export const ringsOf = (world: WorldState, id: number): number => {
  const seat = world.settlements.get(id)?.tile;
  const holdings = world.meta.settlements.find((known) => known.id === id)?.holdings;
  if (seat === undefined || !holdings) {
    return 1;
  }
  if ((districtOffersOf(world).find(({ settlement }) => settlement === id)?.rings ?? 1) >= DISTRICT_REACH) {
    return DISTRICT_REACH;
  }
  const own = new Set([
    ...holdings.districts.map(({ tile }) => tile),
    ...holdings.buildings.map((building) => world.buildings.get(building.id)?.tile),
  ]);
  return ringTilesOf(world, seat, DISTRICT_REACH).some(({ tile, ring }) => ring === DISTRICT_REACH && own.has(tile))
    ? DISTRICT_REACH
    : 1;
};
