import { describe, expect, it } from "vitest";

import { createHexLayout, hexCenter, hexCorners, neighborAcross, pathCenters, wrapBounds } from "./hexLayout";

const layout = createHexLayout(32);
const map = { columns: 10, rows: 6 };

describe("the neighbor across an edge", () => {
  it.each([
    ["an even row", { col: 4, row: 2 }],
    ["an odd row", { col: 4, row: 3 }],
  ])("lies beyond the middle of that edge, on %s", (_, hex) => {
    const center = hexCenter(layout, hex);
    const corners = hexCorners(layout);
    for (let edge = 0; edge < 6; edge++) {
      const next = (edge + 1) % 6;
      // the middle of the edge, halfway to the neighbor's center
      const middle = {
        x: (corners[2 * edge] + corners[2 * next]) / 2,
        y: (corners[2 * edge + 1] + corners[2 * next + 1]) / 2,
      };
      const neighbor = neighborAcross(map, hex, edge);
      expect(neighbor).not.toBeNull();
      const across = hexCenter(layout, neighbor!);
      expect(across.x - center.x).toBeCloseTo(2 * middle.x);
      expect(across.y - center.y).toBeCloseTo(2 * middle.y);
    }
  });

  it("wraps around east-west and stops at the poles", () => {
    expect(neighborAcross(map, { col: 9, row: 2 }, 1)).toStrictEqual({ col: 0, row: 2 });
    expect(neighborAcross(map, { col: 0, row: 2 }, 4)).toStrictEqual({ col: 9, row: 2 });
    expect(neighborAcross(map, { col: 3, row: 0 }, 0)).toBeNull();
    expect(neighborAcross(map, { col: 3, row: 5 }, 2)).toBeNull();
  });
});

describe("the centers along a path", () => {
  const tile = (col: number, row: number) => row * map.columns + col;
  const { period } = wrapBounds(layout, map);
  /** The longest step of a path, in hexes. */
  const longest = (centers: { x: number; y: number }[]) =>
    Math.max(...centers.slice(1).map(({ x, y }, i) => Math.hypot(x - centers[i].x, y - centers[i].y))) / layout.width;

  it("are those of its hexes, away from the seam", () => {
    const hexes = [
      { col: 3, row: 2 },
      { col: 4, row: 2 },
      { col: 4, row: 3 },
    ];
    expect(
      pathCenters(
        layout,
        map,
        hexes.map(({ col, row }) => tile(col, row)),
      ),
    ).toStrictEqual(hexes.map((hex) => hexCenter(layout, hex)));
  });

  it.each([
    ["east", [tile(8, 2), tile(9, 2), tile(0, 2), tile(1, 2)], 1],
    ["west", [tile(1, 2), tile(0, 2), tile(9, 2), tile(8, 2)], -1],
    ["diagonally east", [tile(9, 3), tile(0, 4), tile(0, 5)], 1],
  ])("cross the seam going %s, a hex at a time", (_, tiles, way) => {
    const centers = pathCenters(layout, map, tiles);
    expect(longest(centers)).toBeCloseTo(1);
    // from where it stands, to its destination on the next copy of the map
    const last = tiles[tiles.length - 1];
    const end = hexCenter(layout, { col: last % map.columns, row: Math.floor(last / map.columns) });
    expect(centers[centers.length - 1].x).toBeCloseTo(end.x + way * period);
  });

  it("stay on the next copy once over the seam, and come back with the path", () => {
    const around = [tile(9, 2), tile(0, 2), tile(1, 2), tile(0, 2), tile(9, 2)];
    const centers = pathCenters(layout, map, around);
    expect(longest(centers)).toBeCloseTo(1);
    expect(centers[4]).toStrictEqual(centers[0]);
  });

  it("are none for no path", () => {
    expect(pathCenters(layout, map, [])).toStrictEqual([]);
  });
});
