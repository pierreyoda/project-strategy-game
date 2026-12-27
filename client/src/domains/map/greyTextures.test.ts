import { describe, expect, it } from "vitest";

import { greyTint } from "./greyTextures";

describe("a greyed mark", () => {
  it("has no hue left, whatever the nation's colour", () => {
    for (const color of [0x4f9ddb, 0xd4604f, 0x6fbf73, 0xffffff, 0x000000]) {
      const grey = greyTint(color);
      expect([(grey >> 16) & 0xff, (grey >> 8) & 0xff]).toStrictEqual([grey & 0xff, grey & 0xff]);
    }
  });

  it("is darker than the colour was, and as dark as the drawing around it", () => {
    expect(greyTint(0xffffff)).toBe(0xbfbfbf);
    expect(greyTint(0x000000)).toBe(0);
  });
});
