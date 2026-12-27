import { describe, expect, it } from "vitest";
import { RoadGround, type RoadPlan, type RoadsMeta, type WorldDeltaData } from "../session/protocol";
import { constructionsOf } from "./mapEntities";
import type { RoadToolState } from "./roadTool.svelte";
import { isRoadKey, mountainsOf, roadDraftOf, roadHint, roadSketchOf, roadWorksOf } from "./roads";
import { shortfallText, stocksOf } from "./stocks";
import { MINE, VIEWER, holdingsOf, snapshotOf, worldOf } from "./testWorld";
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

const NO_WORKS: RoadsMeta = { cost: { credits: 20, metals: 10 }, rough: 2, tilesPerTurn: 1, works: [] };

describe("roads being laid", () => {
  it("are drawn for what is left of them, the turns on the tile they have reached", () => {
    const works = [
      { path: [0, 1, 2], front: 1, turnsLeft: 2, turnsTotal: 5 },
      { path: [4, 5], front: 5, turnsLeft: 1, turnsTotal: 1 },
    ];
    const world = worldOf(6, { roads: { ...NO_WORKS, works } }, [{}, {}, {}, {}, {}, {}]);
    expect(roadWorksOf(world.meta)).toStrictEqual([
      [0, 1, 2],
      [4, 5],
    ]);
    const constructions = constructionsOf(world);
    expect(constructions.map(({ tile, turnsLeft, turnsTotal }) => [tile, turnsLeft, turnsTotal])).toStrictEqual([
      [1, 2, 5],
      [5, 1, 1],
    ]);
    expect(new Set(constructions.map(({ id }) => id)).size).toBe(2);
  });

  it("are none in a scenario without", () => {
    const world = worldOf(1, {}, [{}]);
    expect([roadWorksOf(world.meta), constructionsOf(world)]).toStrictEqual([[], []]);
  });
});

describe("the road being planned", () => {
  const [SEAT, DUG, PLAIN, PEAK] = [0, 1, 2, 3];
  const world = worldOf(4, { roads: NO_WORKS, settlements: [{ id: SEAT, name: "Landfall", holdings: holdingsOf() }] }, [
    { owner: VIEWER, settlement: true },
    { owner: VIEWER, building: [MINE, 1, 0, 0, 0] },
    {},
    {},
  ]);
  const plan: RoadPlan = {
    path: [SEAT, DUG, PLAIN],
    tiles: 2,
    cost: { credits: 60, metals: 30 },
    turns: 2,
    walkBefore: 7,
    walkAfter: 2,
  };
  const TOOL: RoadToolState = {
    on: true,
    ground: Uint8Array.of(RoadGround.Start, RoadGround.Start, RoadGround.Open, RoadGround.Mountains),
    start: null,
    end: null,
    settled: false,
    plan: null,
    ready: false,
    refusal: null,
    barred: null,
  };
  const STARTED: RoadToolState = { ...TOOL, start: SEAT };
  const PLANNED: RoadToolState = { ...STARTED, end: PLAIN, plan, ready: true };
  const stocks = (credits: number, metals: number) => {
    const held = stocksOf(world.meta, VIEWER);
    held.credits.quantity = credits;
    held.metals.quantity = metals;
    return held;
  };

  it("is drawn over the mountains struck out, with what it takes", () => {
    const mountains = mountainsOf(TOOL);
    expect(mountains).toStrictEqual([PEAK]);
    expect(roadSketchOf({ ...TOOL, on: false }, mountains)).toBeNull();
    expect(roadSketchOf(PLANNED, mountains)).toStrictEqual({
      barred: [PEAK],
      start: SEAT,
      path: plan.path,
      tag: { tiles: 2, turns: 2 },
      refused: null,
    });
  });

  it("is refused on the tile under the pointer, or where it would end", () => {
    const barred = { tile: PEAK, ground: RoadGround.Mountains };
    expect(roadSketchOf({ ...STARTED, barred }, [])?.refused).toStrictEqual({
      tile: PEAK,
      text: "No road over mountains",
      icon: "mountain",
    });
    const refusal = "there is no way for a road there";
    expect(roadSketchOf({ ...STARTED, end: PLAIN, refusal }, [])?.refused).toStrictEqual({
      tile: PLAIN,
      text: "There is no way for a road there",
    });
  });

  it("goes by the names of what it joins", () => {
    expect(roadDraftOf(world, TOOL, stocks(0, 0)).title).toBe("Nothing planned");
    expect(roadDraftOf(world, STARTED, stocks(0, 0)).title).toBe("From Landfall");
    expect(roadDraftOf(world, PLANNED, stocks(0, 0)).title).toBe("Landfall to tile 2, 0");
    const toMine = { ...PLANNED, start: DUG, plan: { ...plan, path: [DUG, SEAT] } };
    expect(roadDraftOf(world, toMine, stocks(0, 0)).title).toBe("The mine to Landfall");
  });

  it("counts whole points, and says what is missing to pay for it", () => {
    expect(roadDraftOf(world, PLANNED, stocks(60, 30)).road).toStrictEqual({
      tiles: 2,
      turns: 2,
      cost: plan.cost,
      walk: { before: 3.5, after: 1 },
      lacking: [],
    });
    const lacking = (credits: number, metals: number) =>
      roadDraftOf(world, PLANNED, stocks(credits, metals)).road?.lacking.map(shortfallText);
    expect(lacking(60, 25)).toStrictEqual(["5 more metals"]);
    expect(lacking(0, 0)).toStrictEqual(["60 more credits", "30 more metals"]);
  });

  it("tells why there is none", () => {
    const draft = roadDraftOf(
      world,
      { ...STARTED, end: PLAIN, refusal: "there is no way for a road there" },
      stocks(0, 0),
    );
    expect(draft).toStrictEqual({
      title: "From Landfall",
      hint: "There is no way for a road there.",
      refused: true,
      road: null,
    });
  });

  it("says what the next click does", () => {
    expect(roadHint(TOOL)).toContain("to start from it");
    expect(roadHint(STARTED)).toContain("Shift-click");
    expect(roadHint({ ...PLANNED, settled: true })).toContain("instead");
  });
});

describe("isRoadKey", () => {
  const press = (key: string, held = {}) => isRoadKey({ key, ctrlKey: false, metaKey: false, altKey: false, ...held });

  it("is the letter of the tooltip, in either case, without a modifier", () => {
    expect([press("b"), press("B"), press("n"), press("b", { metaKey: true })]).toStrictEqual([
      true,
      true,
      false,
      false,
    ]);
  });
});
