import { describe, expect, it } from "vitest";

import { createHexLayout } from "./hexLayout";
import { hatchStripes, roadPieces } from "./roadSketch";

const [NE, E, SW, W] = [1 << 0, 1 << 1, 1 << 3, 1 << 4];
const COLUMNS = 6;
const at = (col: number, row: number) => row * COLUMNS + col;
const mapWith = (roads: Record<number, number> = {}) => {
  const roadMasks = new Uint8Array(COLUMNS * 4);
  for (const [tile, mask] of Object.entries(roads)) {
    roadMasks[Number(tile)] = mask;
  }
  return { columns: COLUMNS, rows: 4, roadMasks };
};

describe("roadPieces", () => {
  it("joins the tiles of a path, one after the other", () => {
    expect(roadPieces(mapWith(), [at(1, 1), at(2, 1), at(3, 0)])).toStrictEqual([
      { tile: at(1, 1), mask: E },
      { tile: at(2, 1), mask: W | NE },
      { tile: at(3, 0), mask: SW },
    ]);
  });

  it("goes over the seam", () => {
    expect(roadPieces(mapWith(), [at(5, 2), at(0, 2)])).toStrictEqual([
      { tile: at(5, 2), mask: E },
      { tile: at(0, 2), mask: W },
    ]);
  });

  it("draws what is there already with what is new, and leaves the rest of it alone", () => {
    const roads = { [at(0, 1)]: E, [at(1, 1)]: E | W, [at(2, 1)]: W };
    expect(roadPieces(mapWith(roads), [at(0, 1), at(1, 1), at(2, 1), at(3, 1)])).toStrictEqual([
      { tile: at(2, 1), mask: W | E },
      { tile: at(3, 1), mask: W },
    ]);
  });

  it("has nothing for a path of a tile or none", () => {
    expect(roadPieces(mapWith(), [])).toStrictEqual([]);
    expect(roadPieces(mapWith(), [at(1, 1)])).toStrictEqual([]);
  });
});

describe("hatchStripes", () => {
  const layout = createHexLayout(32);
  const stripes = hatchStripes(layout);

  it("stays within the hex", () => {
    expect(stripes.length).toBeGreaterThan(6);
    for (const stripe of stripes) {
      for (let i = 0; i < stripe.length; i += 2) {
        const [x, y] = [Math.abs(stripe[i]), Math.abs(stripe[i + 1])];
        expect(x).toBeLessThanOrEqual(layout.width / 2 + 1e-6);
        expect(y + x / Math.sqrt(3)).toBeLessThanOrEqual(layout.size + 1e-6);
      }
    }
  });

  it("runs on from a hex to the next", () => {
    // where the stripes cross the east side is where they cross the west one
    const crossings = (side: number) =>
      stripes
        .flatMap((stripe) =>
          stripe.flatMap((x, i) => (i % 2 === 0 && Math.abs(x - side) < 1e-6 ? [stripe[i + 1]] : [])),
        )
        .map((y) => Math.round(1000 * y) || 0)
        .sort((first, second) => first - second);
    expect(crossings(layout.width / 2)).toStrictEqual(crossings(-layout.width / 2));
    expect(crossings(layout.width / 2).length).toBeGreaterThan(0);
  });
});
