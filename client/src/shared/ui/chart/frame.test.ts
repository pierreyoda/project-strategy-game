import { describe, expect, it } from "vitest";

import { extentOf, nearestPoint } from "./frame";

describe("a chart", () => {
  it("reads the point nearest to the pointer along its horizontal axis", () => {
    const points = [-2, -1, 0, 3].map((x) => ({ x, y: 10 * x }));
    expect(nearestPoint(points, -1.4)).toStrictEqual({ x: -1, y: -10 });
    expect(nearestPoint(points, 1.6)).toStrictEqual({ x: 3, y: 30 });
    expect(nearestPoint(points, -40)).toStrictEqual({ x: -2, y: -20 });
    expect(nearestPoint([], 0)).toBeNull();
  });

  it("goes as far as its values, and as what they are read against", () => {
    expect(extentOf([], [900, 1100])).toStrictEqual([900, 1100]);
    expect(extentOf([950, 1240], [900, 1100])).toStrictEqual([900, 1240]);
    expect(extentOf([420], [900, 1100])).toStrictEqual([420, 1100]);
  });
});
