import { describe, expect, it } from "vitest";

import { type CameraView, cameraMove } from "./framing";

describe("where the camera goes for a panel", () => {
  /** A map 4,000 around, seen at half its size from its north-western corner: 2,000 by 1,600 of it. */
  const VIEW: CameraView = { left: 0, top: 0, width: 1000, height: 800, scale: 0.5 };
  const MAP = { period: 4000, around: 100 };
  const move = (x: number, y: number, unlessShown = true, insetLeft = 400) =>
    cameraMove({ x, y }, VIEW, { insetLeft, unlessShown }, MAP);

  it("puts the target in the middle of what the panel leaves", () => {
    // 400 to 1,000 on the screen: 700 is 1,400 in the world
    expect(move(1500, 900, false)).toStrictEqual({ x: 100, y: 100 });
    expect(move(1500, 900, false, 0)).toStrictEqual({ x: 500, y: 100 });
  });

  it("goes the nearest way around the map", () => {
    expect(move(3900, 800, false)).toStrictEqual({ x: -1500, y: 0 });
  });

  it("stays when the target is in sight, if told to", () => {
    expect(move(1500, 100)).toBeNull();
    expect(move(900, 800), "right next to the panel").toBeNull();
  });

  it("brings what is under the panel out of it, and no further than the middle", () => {
    // its tiles start 100 into the world, 750 short of the panel's edge, and 24 px on the screen are 48
    expect(move(200, 100)).toStrictEqual({ x: -748, y: 0 });
    expect(cameraMove({ x: 900, y: 100 }, VIEW, { insetLeft: 900, unlessShown: true }, MAP)).toStrictEqual({
      x: -1000,
      y: 0,
    });
  });

  it("goes all the way to a target out of sight, wherever it is", () => {
    expect(move(2500, 800), "east of it").toStrictEqual({ x: 1100, y: 0 });
    expect(move(1500, 2000), "south of it").toStrictEqual({ x: 100, y: 1200 });
    expect(
      cameraMove({ x: 1500, y: 100 }, { ...VIEW, top: 500 }, { insetLeft: 0, unlessShown: true }, MAP),
    ).toStrictEqual({
      x: 500,
      y: -1200,
    });
  });
});
