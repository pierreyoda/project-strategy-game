import { type HexLayout, type Point, hexCorners, neighborAcross } from "./hexLayout";
import type { HexMapData } from "./hexMap";

/** A road being drawn on the map before it is ordered, as the road tool has it. */
export type RoadSketch = {
  /** The tiles struck out: no road ever crosses them. */
  barred: readonly number[];
  /** Where it starts, outlined in white. */
  start: number | null;
  /** The tiles it goes through, from the start to the end, lit in the accent. Empty while there is no road. */
  path: readonly number[];
  /** What is said over its end. */
  tag: { tiles: number; turns: number } | null;
  /** The tile it cannot go to, in red, and why. */
  refused: { tile: number; text: string; icon?: "mountain" } | null;
};

/** What a tile shows of a road: the edges it leaves by, a bit each, as in `HexMapData.roadMasks`. */
export type RoadPiece = { tile: number; mask: number };

const tileCoords = (columns: number, tile: number) => ({ col: tile % columns, row: Math.floor(tile / columns) });

/**
 * What the tiles of a path show once it is laid, for those a link is still missing on: each piece is the whole
 * of its tile's road, what is there already included, to be drawn in its place.
 */
export const roadPieces = (
  map: Pick<HexMapData, "columns" | "rows" | "roadMasks">,
  path: readonly number[],
): RoadPiece[] => {
  const added = new Map<number, number>();
  const link = (tile: number, edge: number) => added.set(tile, (added.get(tile) ?? 0) | (1 << edge));
  for (let step = 1; step < path.length; step++) {
    const [from, to] = [path[step - 1], path[step]];
    for (let edge = 0; edge < 6; edge++) {
      const across = neighborAcross(map, tileCoords(map.columns, from), edge);
      if (
        !across ||
        across.row * map.columns + across.col !== to ||
        ((map.roadMasks?.[from] ?? 0) & (1 << edge)) !== 0
      ) {
        continue;
      }
      link(from, edge);
      link(to, (edge + 3) % 6);
      // on a map two tiles wide a tile has the same neighbor on both sides: one link is enough
      break;
    }
  }
  return [...added].map(([tile, mask]) => ({ tile, mask: mask | (map.roadMasks?.[tile] ?? 0) }));
};

/**
 * How many stripes cross a hex from one side to the other, and how many more from a row to the next. Whole
 * numbers of them, so that those of two hexes side by side run on into each other; these ones lean at 46°, a
 * fifth of the hex's radius apart.
 */
const STRIPES = { across: 6, down: 8 };
/** The width of a stripe, as a share of what separates two. */
const STRIPE_SHARE = 0.36;

/** The part of a convex polygon on one side of a line, where `side` is positive. */
const clipped = (polygon: readonly Point[], side: (point: Point) => number): Point[] =>
  polygon.flatMap((from, index) => {
    const to = polygon[(index + 1) % polygon.length];
    const [before, after] = [side(from), side(to)];
    const kept = before >= 0 ? [from] : [];
    if (before >= 0 === after >= 0) {
      return kept;
    }
    const share = before / (before - after);
    return [...kept, { x: from.x + (to.x - from.x) * share, y: from.y + (to.y - from.y) * share }];
  });

/** The stripes striking out a hex centered at (0, 0), as flat x and y pairs of polygons. */
export const hatchStripes = (layout: HexLayout): number[][] => {
  const flat = hexCorners(layout);
  const hex = Array.from({ length: 6 }, (_, i) => ({ x: flat[2 * i], y: flat[2 * i + 1] }));
  // grows by one from a stripe to the next
  const across = STRIPES.across / layout.width;
  const down = (STRIPES.down - STRIPES.across / 2) / layout.rowHeight;
  const rank = ({ x, y }: Point) => across * x + down * y;
  const reach = Math.ceil(Math.max(...hex.map(rank)));
  return Array.from({ length: 2 * reach + 1 }, (_, i) => i - reach)
    .map((stripe) =>
      clipped(
        clipped(hex, (point) => rank(point) - stripe),
        (point) => stripe + STRIPE_SHARE - rank(point),
      ),
    )
    .filter(({ length }) => length > 2)
    .map((stripe) => stripe.flatMap(({ x, y }) => [x, y]));
};
