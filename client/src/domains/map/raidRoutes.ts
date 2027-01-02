import { type HexLayout, type Point, hexCenter, pathCenters } from "./hexLayout";
import type { HexMapData } from "./hexMap";
import type { TagTone } from "./mapTag";

/** A raid on its way to something of the player's, as the map draws it: an arrow, and when it sets out. */
export type RaidRoute = {
  /** The tile it is after. */
  target: number;
  /** The tile it comes from, `null` while nobody knows: then only the side it comes from is drawn. */
  from: number | null;
  /** That side, seen from the target: a step east and a step south, one long. */
  side: Point;
  /** The color of the raiders. */
  color: number;
  /** "Sets out in 3 turns". */
  label: string;
  tone: TagTone;
};

/** How far the arrow stays from the middle of the tiles it joins, and how long it is without one to start from. */
const ROUTE = { from: 0.75, short: 0.95, length: 4 };

/**
 * Where a raid's arrow starts and ends, and where its label goes: in the middle of it or, without a tile to start
 * from, at its tail, which is where whoever reads it should look.
 */
export const routeLine = (
  layout: HexLayout,
  map: Pick<HexMapData, "columns" | "rows">,
  { target, from, side }: Pick<RaidRoute, "target" | "from" | "side">,
): { start: Point; end: Point; label: Point } => {
  const { size } = layout;
  const along = (at: Point, { x, y }: Point, by: number): Point => ({
    x: at.x + x * by * size,
    y: at.y + y * by * size,
  });
  if (from === null || from === target) {
    const at = hexCenter(layout, { col: target % map.columns, row: Math.floor(target / map.columns) });
    const start = along(at, side, ROUTE.length);
    return { start, end: along(at, side, ROUTE.short), label: start };
  }
  const [first, last] = pathCenters(layout, map, [from, target]);
  const length = Math.hypot(last.x - first.x, last.y - first.y);
  const way = { x: (last.x - first.x) / length, y: (last.y - first.y) / length };
  const start = along(first, way, ROUTE.from);
  const end = along(last, way, -ROUTE.short);
  return { start, end, label: { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 } };
};
