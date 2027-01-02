import { describe, expect, it } from "vitest";

import { createHexLayout, hexCenter, wrapBounds } from "./hexLayout";
import { routeLine } from "./raidRoutes";

const layout = createHexLayout(10);
const map = { columns: 20, rows: 10 };
const at = (col: number, row: number) => row * map.columns + col;
const EAST = { x: 1, y: 0 };

describe("a raid's arrow", () => {
  it("goes from the lair to what it is after, short of both, its label halfway", () => {
    const [lair, town] = [hexCenter(layout, { col: 12, row: 4 }), hexCenter(layout, { col: 5, row: 4 })];
    const { start, end, label } = routeLine(layout, map, { from: at(12, 4), target: at(5, 4), side: EAST });
    expect(start.x).toBeLessThan(lair.x);
    expect(end.x).toBeGreaterThan(town.x);
    expect(start.x).toBeGreaterThan(end.x);
    expect([start.y, end.y, label.y]).toStrictEqual([town.y, town.y, town.y]);
    expect(label.x).toBeCloseTo((start.x + end.x) / 2);
  });

  it("crosses the east-west seam rather than the whole map", () => {
    const { start, end } = routeLine(layout, map, { from: at(18, 4), target: at(1, 4), side: EAST });
    expect(Math.abs(start.x - end.x)).toBeLessThan(wrapBounds(layout, map).period / 4);
  });

  it("only tells the side it comes from while nobody knows the lair, its label at its tail", () => {
    const town = hexCenter(layout, { col: 5, row: 4 });
    const { start, end, label } = routeLine(layout, map, { from: null, target: at(5, 4), side: EAST });
    expect(start.x).toBeGreaterThan(end.x);
    expect(end.x).toBeGreaterThan(town.x);
    expect(start.y).toBe(town.y);
    expect(label).toStrictEqual(start);
  });
});
