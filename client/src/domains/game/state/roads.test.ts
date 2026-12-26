import { describe, expect, it } from "vitest";
import type { WorldDeltaData } from "../session/protocol";
import { VIEWER, snapshotOf, worldOf } from "./testWorld";
import { applyProjection, neighborsOf, toHexMapData } from "./worldState";

const [EAST, WEST] = [1 << 1, 1 << 4];

describe("roads", () => {
  it("are the simulation's, drawn as they come", () => {
    const world = worldOf(3, {}, [{ owner: VIEWER, settlement: true, roads: EAST }, { roads: WEST }, {}]);
    expect(toHexMapData(world).roadMasks).toEqual(new Uint8Array([EAST, WEST, 0]));
  });

  it("are patched in place, for the map drawn from them", () => {
    const world = worldOf(3, {}, [{ owner: VIEWER, settlement: true, roads: EAST }, { roads: WEST }, {}]);
    const masks = toHexMapData(world).roadMasks;
    const delta: WorldDeltaData = {
      ...snapshotOf(2, {}, [{ roads: EAST | WEST }, { roads: WEST }]),
      tileIndices: Uint32Array.of(1, 2),
      unitsRemoved: new Uint32Array(),
      buildingsRemoved: new Uint32Array(),
      settlementsRemoved: new Uint32Array(),
    };
    expect(applyProjection(world, { kind: "delta", delta }).dirtyTiles).toEqual(Uint32Array.of(1, 2));
    expect(masks).toEqual(new Uint8Array([EAST, EAST | WEST, WEST]));
  });

  // core's `roads::across`, on the same tiles
  it("leave a tile by the edges core counts, around the back of the map too", () => {
    const world = worldOf(
      6,
      {},
      Array.from({ length: 30 }, () => ({})),
    );
    const at = (col: number, row: number) => row * 6 + col;
    expect(neighborsOf(world, at(2, 2))).toEqual([at(2, 1), at(3, 2), at(2, 3), at(1, 3), at(1, 2), at(1, 1)]);
    expect(neighborsOf(world, at(5, 1))).toEqual([at(0, 0), at(0, 1), at(0, 2), at(5, 2), at(4, 1), at(5, 0)]);
  });
});
