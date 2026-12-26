import { describe, expect, it } from "vitest";

import type { SettlementHoldings } from "../session/protocol";
import { ringTilesOf, ringsOf } from "./rings";
import { MINE, type TestTile, VIEWER, holdingsOf, offerOf, worldOf } from "./testWorld";

const COLUMNS = 9;
const ROWS = 7;
const at = (col: number, row: number) => row * COLUMNS + col;
const map = { columns: COLUMNS, rows: ROWS };

describe("the tiles around another", () => {
  it("are those next to it, clockwise from the north-east", () => {
    expect(ringTilesOf(map, at(4, 2), 1)).toStrictEqual([
      { tile: at(4, 2), ring: 0, at: { x: 0, y: 0 } },
      { tile: at(4, 1), ring: 1, at: { x: 0.5, y: -0.75 } },
      { tile: at(5, 2), ring: 1, at: { x: 1, y: 0 } },
      { tile: at(4, 3), ring: 1, at: { x: 0.5, y: 0.75 } },
      { tile: at(3, 3), ring: 1, at: { x: -0.5, y: 0.75 } },
      { tile: at(3, 2), ring: 1, at: { x: -1, y: 0 } },
      { tile: at(3, 1), ring: 1, at: { x: -0.5, y: -0.75 } },
    ]);
  });

  it("are then the twelve around those, clockwise too", () => {
    const second = ringTilesOf(map, at(4, 2), 2).slice(7);
    expect(second.map(({ tile, at: { x, y } }) => [tile, x, y])).toStrictEqual([
      [at(5, 0), 1, -1.5],
      [at(5, 1), 1.5, -0.75],
      [at(6, 2), 2, 0],
      [at(5, 3), 1.5, 0.75],
      [at(5, 4), 1, 1.5],
      [at(4, 4), 0, 1.5],
      [at(3, 4), -1, 1.5],
      [at(2, 3), -1.5, 0.75],
      [at(2, 2), -2, 0],
      [at(2, 1), -1.5, -0.75],
      [at(3, 0), -1, -1.5],
      [at(4, 0), 0, -1.5],
    ]);
    expect(second.every(({ ring }) => ring === 2)).toBe(true);
  });

  it("go on across the seam where the map wraps around", () => {
    const tiles = ringTilesOf(map, at(0, 2), 2).map(({ tile }) => tile);
    expect(tiles).toHaveLength(19);
    expect(tiles).toEqual(expect.arrayContaining([at(8, 1), at(8, 2), at(7, 2), at(8, 4)]));
  });

  it("leave out what is beyond a pole, and only that", () => {
    const around = (row: number) => ringTilesOf(map, at(4, row), 2);
    for (const row of [0, ROWS - 1]) {
      // the row it lies on, five wide, then one of four and one of three
      expect(around(row)).toHaveLength(12);
    }
    for (const row of [1, ROWS - 2]) {
      expect(around(row)).toHaveLength(16);
    }
  });

  it("are each there once, on a map too narrow for both rings", () => {
    const tiles = ringTilesOf({ columns: 3, rows: 5 }, 7, 2).map(({ tile }) => tile);
    expect(new Set(tiles).size).toBe(tiles.length);
  });
});

describe("how many rings go with a settlement", () => {
  const SEAT = at(4, 3);
  const rings = (offered: number, holdings: Partial<SettlementHoldings> = {}, tiles: Record<number, TestTile> = {}) => {
    const world = worldOf(
      COLUMNS,
      {
        districtOffers: [offerOf(SEAT, [], { rings: offered })],
        settlements: [{ id: SEAT, name: "Landfall", holdings: holdingsOf(holdings) }],
      },
      Array.from({ length: COLUMNS * ROWS }, (_, index) => ({
        owner: VIEWER,
        settlement: index === SEAT,
        ...tiles[index],
      })),
    );
    return ringsOf(world, SEAT);
  };

  it("is one until its districts can go further", () => {
    expect(rings(1)).toBe(1);
    expect(rings(2)).toBe(2);
  });

  it("stays two for what it has there, but not for a mine it runs further away", () => {
    const district = (tile: number) => ({ districts: [{ tile, turnsLeft: 0, turnsTotal: 0 }] });
    expect(rings(1, district(at(5, 3)))).toBe(1);
    expect(rings(1, district(at(6, 3)))).toBe(2);

    const mine = { building: [MINE, 1, 0, 0, 0] } satisfies TestTile;
    const buildings = [{ id: 0, changes: {} }];
    expect(rings(1, { buildings }, { [at(6, 3)]: mine })).toBe(2);
    expect(rings(1, { buildings }, { [at(8, 3)]: mine })).toBe(1);
  });
});
