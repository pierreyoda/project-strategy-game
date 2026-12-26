import { describe, expect, it } from "vitest";

import { TerrainKind } from "../../map/terrain";
import { BuildingState, type OutpostsMeta, TileVisibility } from "../session/protocol";
import { outpostChangesOf, supplyMarksOf, unitSupplyOf } from "./outposts";
import { settlementViewOf } from "./settlement";
import { MINE, NODE, NO_OUTPOSTS, POST, RIVAL, type TestTile, VIEWER, holdingsOf, offerOf, worldOf } from "./testWorld";
import { tileViewOf } from "./tileDetails";

const { UnderConstruction, SwitchedOff } = BuildingState;

/** A tile an outpost can stand on: nobody's land, in sight and in supply. */
const OPEN: TestTile = { supplied: true };

/** The first tile of a row, the others being empty land, for a nation with `outposts`. */
const viewOf = (tile: TestTile, outposts: OutpostsMeta = NO_OUTPOSTS, others: TestTile[] = [{}, {}, {}]) =>
  tileViewOf(worldOf(1 + others.length, { outposts }, [tile, ...others]), 0, VIEWER);
const slotOn = (...args: Parameters<typeof viewOf>) => viewOf(...args).slot;
const reasonOn = (...args: Parameters<typeof viewOf>) => {
  const slot = slotOn(...args);
  return slot.state === "none" ? slot.reason : slot.state;
};

describe("empty ground", () => {
  it("takes an outpost in sight and in supply, whether it is nobody's or the nation's own", () => {
    expect(slotOn(OPEN)).toStrictEqual({ state: "open" });
    expect(slotOn({ ...OPEN, owner: VIEWER })).toStrictEqual({ state: "open" });
    expect(slotOn({ ...OPEN, owner: RIVAL }).state).toBe("foreign");
  });

  it("offers each outpost at its price and what those there are add, and no building", () => {
    const dearer = { ...NO_OUTPOSTS, surcharge: { credits: 50, metals: 20 } };
    const { figures } = viewOf(OPEN, dearer);
    expect(figures.options).toBeUndefined();
    expect(figures.outposts?.map(({ template, cost }) => [template, cost])).toStrictEqual([
      ["post", { credits: 150, metals: 20 }],
      ["node", { credits: 300, metals: 140 }],
    ]);
    expect(figures.outposts?.[1]).toMatchObject({ turns: 3, outpost: { supply: 5 }, grid: { from: 0, to: -1 } });
  });

  it("says why none can stand there, sight first", () => {
    const cannot = (reason: string) => `No outpost can stand here: ${reason}.`;
    expect(reasonOn({ ...OPEN, visibility: TileVisibility.Fogged, deposit: ["oil", 2] })).toBe(
      cannot("it is out of sight"),
    );
    expect(reasonOn({ supplied: false })).toBe(cannot("it is out of supply"));
    expect(reasonOn({ ...OPEN, deposit: ["oil", 2] })).toContain("a deposit lies under it");
    expect(reasonOn({ ...OPEN, deposit: ["oil", 0] }), "run dry").toBe("open");
    expect(reasonOn({ ...OPEN, terrain: TerrainKind.ShallowWater })).toBe("Nothing can be built on water.");

    const refused = { ...NO_OUTPOSTS, surcharge: null, refusal: "it has six already" };
    expect(reasonOn(OPEN, refused)).toBe(cannot("it has six already"));
  });

  it("is refused next to a rival's unit, not next to the nation's own", () => {
    const beside = (unit: TestTile) => reasonOn(OPEN, NO_OUTPOSTS, [unit, {}, {}]);
    expect(beside({ owner: RIVAL, unit: true })).toBe("No outpost can stand here: a rival's unit is too close.");
    expect(beside({ owner: VIEWER, unit: true })).toBe("open");
    // on the map's other edge, which is next to it: it wraps around
    expect(reasonOn(OPEN, NO_OUTPOSTS, [{}, {}, { owner: RIVAL, unit: true }])).toContain("too close");
    expect(reasonOn(OPEN, NO_OUTPOSTS, [{}, { owner: RIVAL, unit: true }, {}]), "two tiles away").toBe("open");
  });

  it("is left to the districts of a settlement less than three tiles away, a rival's as well", () => {
    /** The slot `distance` tiles east of a settlement, on a map too wide for the way round to be shorter. */
    const east = (distance: number, owner = VIEWER, offers = [offerOf(0, [1])]) => {
      const row: TestTile[] = Array.from({ length: 8 }, () => OPEN);
      row[0] = { owner, settlement: true };
      const settlements = [{ id: 0, name: "Landfall", holdings: owner === VIEWER ? holdingsOf() : null }];
      const viewer = { outposts: NO_OUTPOSTS, settlements, districtOffers: owner === VIEWER ? offers : [] };
      return tileViewOf(worldOf(row.length, viewer, row), distance, VIEWER);
    };
    const tooClose = "a settlement is less than three tiles away";
    expect(east(1).slot, "a district, and that alone").toStrictEqual({ state: "land" });
    expect(east(1).figures.outposts).toBeUndefined();
    expect(east(2).slot).toStrictEqual({
      state: "none",
      reason: `The tiles next to Landfall come first for its districts. Nor can an outpost stand here: ${tooClose}.`,
    });
    const refused = offerOf(0, [1], { terms: null, refusal: "it has six already" });
    expect(east(1, VIEWER, [refused]).slot).toStrictEqual({
      state: "none",
      reason: `No district can be laid out here: it has six already. Nor can an outpost stand here: ${tooClose}.`,
    });
    expect(east(3).slot).toStrictEqual({ state: "open" });

    expect(east(2, RIVAL).slot).toStrictEqual({ state: "none", reason: `No outpost can stand here: ${tooClose}.` });
    expect(east(3, RIVAL).slot).toStrictEqual({ state: "open" });
  });

  it("is not told of outposts by a scenario without any", () => {
    const slot = tileViewOf(worldOf(4, {}, [OPEN, {}, {}, {}]), 0, VIEWER).slot;
    expect(slot).toStrictEqual({ state: "none", reason: "Only the nation's own land can be built on." });
  });
});

describe("an outpost standing", () => {
  const node = (state: number, cutOff: number[] = []) =>
    viewOf({ owner: VIEWER, building: [NODE, 1, state, 0, 0] }, { ...NO_OUTPOSTS, cutOff });

  it("tells what it does, now and at its next level", () => {
    const { details, figures } = node(0);
    expect(details.building).toMatchObject({ outpost: true, cutOff: false });
    expect(figures).toMatchObject({ outpost: { supply: 5 }, upgrade: { outpost: { supply: 8 } } });
    expect(figures.switched).toStrictEqual({ from: 0, to: 1 });
  });

  it("changes nothing to the electricity while cut off, switched or raised", () => {
    const { details, figures } = node(0, [0]);
    expect(details.building?.cutOff).toBe(true);
    expect(figures.switched).toBeUndefined();
    expect(figures.upgrade?.cost, "it can be raised all the same").toStrictEqual({ credits: 400, metals: 200 });
    expect(figures.upgrade?.grid).toBeUndefined();
  });
});

describe("what the viewer's outposts change of the turn", () => {
  it("adds them up, and is nothing without any", () => {
    const buildings = [
      { id: 0, changes: { credits: -3, electricity: -1 } },
      { id: 1, changes: { credits: -1 } },
    ];
    expect(outpostChangesOf(worldOf(1, { outposts: { ...NO_OUTPOSTS, buildings } }, [{}]).meta)).toStrictEqual({
      credits: -4,
      electricity: -1,
    });
    expect(outpostChangesOf(null)).toStrictEqual({});
  });
});

describe("what the supply lens marks", () => {
  /** The marks over a row, `cutOff` naming buildings by their order in it. */
  const marksOf = (cutOff: number[], row: TestTile[]) =>
    supplyMarksOf(worldOf(row.length, { outposts: { ...NO_OUTPOSTS, cutOff } }, row));

  it("is what supply comes from: settlements, and nodes at work", () => {
    const node = (state: number, level = 1): TestTile => ({ owner: VIEWER, building: [NODE, level, state, 0, 0] });
    const row = [
      { owner: VIEWER, settlement: true },
      node(0),
      node(SwitchedOff),
      node(UnderConstruction, 0),
      { owner: VIEWER, building: [POST, 1, 0, 0, 0] } satisfies TestTile,
    ];
    expect(marksOf([], row)).toStrictEqual([
      { tile: 0, kind: "source" },
      { tile: 1, kind: "source" },
    ]);
  });

  it("is what goes without: buildings cut off, and units out of supply or about to be", () => {
    const unit: TestTile = { owner: VIEWER, unit: true };
    const row: TestTile[] = [
      { owner: VIEWER, building: [NODE, 1, 0, 0, 0] },
      { owner: VIEWER, building: [MINE, 1, 0, 0, 0] },
      unit,
      { ...unit, supplied: true, turnsUnsupplied: 2 },
      { ...unit, supplied: true },
    ];
    expect(marksOf([0, 1], row)).toStrictEqual([
      { tile: 0, kind: "cutOff" },
      { tile: 1, kind: "cutOff" },
      { tile: 2, kind: "unit" },
      { tile: 3, kind: "unit" },
    ]);
  });

  it("is nothing of a rival's", () => {
    const row: TestTile[] = [
      { owner: RIVAL, settlement: true },
      { owner: RIVAL, building: [NODE, 1, 0, 0, 0] },
      { owner: RIVAL, unit: true },
    ];
    expect(marksOf([], row)).toStrictEqual([]);
  });
});

describe("a unit's supply", () => {
  it("is the turns it went without, and whether its tile has any", () => {
    const row: TestTile[] = [{ owner: VIEWER, unit: true, supplied: true, turnsUnsupplied: 3 }, {}];
    const world = worldOf(2, {}, row);
    expect(unitSupplyOf(world, world.units.get(0)!)).toStrictEqual({ turns: 3, supplied: true });
  });
});

describe("a settlement's balance", () => {
  it("says which of its mines stopped with the outpost that opened their land", () => {
    const holdings = holdingsOf({ buildings: [{ id: 0, changes: {} }] });
    const row: TestTile[] = [
      { owner: VIEWER, settlement: true },
      {},
      { owner: VIEWER, building: [MINE, 1, 0, 0, 0] },
      {},
    ];
    const world = worldOf(
      4,
      { settlements: [{ id: 0, name: "Landfall", holdings }], outposts: { ...NO_OUTPOSTS, cutOff: [0] } },
      row,
    );
    expect(settlementViewOf(world, 0)?.balance.rows[0]).toMatchObject({ name: "Mine", note: "cut off" });
  });
});
