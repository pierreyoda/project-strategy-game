import { describe, expect, it } from "vitest";
import { TileFlags, type WorldDeltaData } from "../session/protocol";
import { TerrainKind, UNKNOWN_TERRAIN } from "../../map/terrain";
import { VIEWER, RIVAL, worldOf, snapshotOf } from "./testWorld";
import { applyProjection, toHexMapData, neighborsOf } from "./worldState";

const district = { owner: VIEWER, district: "laid out" } as const;
const seat = { owner: VIEWER, settlement: true };
const EDGES = [0, 1, 2, 3, 4, 5];
describe("local roads", () => {
  it("uses the preview bit order on even and odd rows", () => {
    for (const center of [7, 12]) {
      const world = worldOf(
        5,
        {},
        Array.from({ length: 25 }, (_, i) => (i === center ? seat : district)),
      );
      expect(toHexMapData(world).roadMasks?.[center]).toBe(63);
      const adjacent = neighborsOf(world, center);
      for (let mask = 0; mask < 64; mask++) {
        const patch = worldOf(
          5,
          {},
          Array.from({ length: 25 }, (_, i) => {
            const edge = adjacent.indexOf(i);
            return i === center ? seat : edge >= 0 && mask & (1 << edge) ? district : {};
          }),
        );
        expect(patch.roadMasks[center]).toBe(mask);
      }
    }
  });
  it("gives each district of two full rings one road, towards its settlement", () => {
    for (const center of [40, 49]) {
      const bare = worldOf(
        9,
        {},
        Array.from({ length: 81 }, () => ({})),
      );
      const around = (tiles: number[]) => tiles.flatMap((tile) => neighborsOf(bare, tile)).filter((i) => i !== null);
      const first = new Set(around([center]));
      const sites = new Set([...first, ...around([...first])].filter((i) => i !== center));
      const world = worldOf(
        9,
        {},
        Array.from({ length: 81 }, (_, i) => (i === center ? seat : sites.has(i) ? district : {})),
      );
      const exits = Array.from(world.roadMasks, (mask) => EDGES.filter((edge) => mask & (1 << edge)));
      expect(sites.size).toBe(18);
      expect(exits.flat()).toHaveLength(2 * 18);
      expect(exits[center]).toEqual(EDGES);
      // the seat's junction and three others, for eighteen districts
      expect(exits.filter((of) => of.length >= 3)).toHaveLength(4);
      // no road turns back on itself past the district it serves
      expect(exits.filter(([a, b, more]) => more === undefined && (b - a === 1 || b - a === 5))).toEqual([]);
    }
  });
  it("goes around mountains, and leaves a district on one without a road", () => {
    const mountain = { ...district, terrain: TerrainKind.Mountains };
    expect([...worldOf(5, {}, [seat, mountain, district, {}, {}]).roadMasks]).toEqual([0, 0, 0, 0, 0]);
    // the far one goes by the row below
    expect([...worldOf(4, {}, [seat, mountain, district, {}, district, district, {}, {}]).roadMasks]).toEqual([
      4, 0, 8, 0, 34, 17, 0, 0,
    ]);
  });
  it("takes its roads from a district that changes hands", () => {
    const world = worldOf(4, {}, [seat, district, district, {}]);
    expect([...world.roadMasks]).toEqual([2, 18, 16, 0]);
    const taken = snapshotOf(1, {}, [{ ...district, owner: RIVAL }]);
    const delta: WorldDeltaData = {
      ...taken,
      tileIndices: Uint32Array.of(1),
      unitsRemoved: new Uint32Array(),
      buildingsRemoved: new Uint32Array(),
      settlementsRemoved: new Uint32Array(),
    };
    expect(applyProjection(world, { kind: "delta", delta }).dirtyTiles).toEqual(new Uint32Array([0, 1, 2]));
    expect([...world.roadMasks]).toEqual([0, 0, 0, 0]);
  });
  it("wraps horizontally and leaves unfinished, foreign and unexplored sites unconnected", () => {
    const world = worldOf(6, {}, [
      seat,
      { ...district, district: "under way" },
      { ...district, owner: RIVAL },
      { ...district, terrain: UNKNOWN_TERRAIN },
      {},
      district,
    ]);
    expect([...world.roadMasks]).toEqual([16, 0, 0, 0, 0, 2]);
  });
  it("repairs both ends of a road across consecutive changes without replacing the map", () => {
    const world = worldOf(5, {}, [seat, district, { ...district, district: "under way" }, district, {}]);
    const masks = toHexMapData(world).roadMasks!;
    const update = (indices: number[], flags: number[]) => {
      const {
        meta,
        terrain,
        vegetation,
        elevations,
        visibility,
        tileOwner,
        tileSphere,
        units,
        buildings,
        settlements,
        deposits,
      } = snapshotOf(
        indices.length,
        {},
        indices.map(() => district),
      );
      const delta: WorldDeltaData = {
        meta,
        terrain,
        vegetation,
        elevations,
        visibility,
        tileOwner,
        tileSphere,
        units,
        buildings,
        settlements,
        deposits,
        tileIndices: Uint32Array.from(indices),
        tileFlags: Uint8Array.from(flags),
        unitsRemoved: new Uint32Array(),
        buildingsRemoved: new Uint32Array(),
        settlementsRemoved: new Uint32Array(),
      };
      return applyProjection(world, { kind: "delta", delta }).dirtyTiles;
    };
    expect([...masks]).toEqual([2, 16, 0, 0, 0]);
    expect(update([2], [TileFlags.District])).toEqual(new Uint32Array([1, 2, 3]));
    expect([...masks]).toEqual([2, 18, 18, 16, 0]);
    expect(update([1, 2], [0, 0])).toEqual(new Uint32Array([0, 1, 2, 3]));
    expect([...masks]).toEqual([0, 0, 0, 0, 0]);
  });
});
