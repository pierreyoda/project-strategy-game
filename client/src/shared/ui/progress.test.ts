import { describe, expect, it } from "vitest";

import { progressSegments } from "./progress";

describe("the segments of a progress bar", () => {
  it("tell what is there from what is about to come or to go", () => {
    expect(progressSegments(20, 80)).toStrictEqual({ kept: 25, coming: 0, going: 0 });
    expect(progressSegments(20, 80, 40)).toStrictEqual({ kept: 25, coming: 50, going: 0 });
    expect(progressSegments(60, 80, -20)).toStrictEqual({ kept: 50, coming: 0, going: 25 });
  });

  it("never go past either end", () => {
    expect(progressSegments(100, 80)).toStrictEqual({ kept: 100, coming: 0, going: 0 });
    expect(progressSegments(60, 80, 40)).toStrictEqual({ kept: 75, coming: 25, going: 0 });
    expect(progressSegments(20, 80, -40)).toStrictEqual({ kept: 0, coming: 0, going: 25 });
    expect(progressSegments(3, 0, 1), "nothing to measure").toStrictEqual({ kept: 0, coming: 0, going: 0 });
  });
});
