import { describe, expect, it } from "vitest";

import { TerrainKind } from "../../map/terrain";
import { BuildingState, type OutpostsMeta, TileVisibility } from "../session/protocol";
import { outpostChangesOf, supplyMarksOf, unitSupplyOf } from "./outposts";
import { settlementViewOf } from "./settlement";
import {
  MINE,
  NODE,
  NO_OUTPOSTS,
  POST,
  RIVAL,
  SILO,
  type TestTile,
  VIEWER,
  holdingsOf,
  offerOf,
  worldOf,
} from "./testWorld";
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

  it("is still refused out of sight with the whole map shown, the tile being drawn in plain sight", () => {
    const view = tileViewOf(
      worldOf(4, { outposts: NO_OUTPOSTS, wholeMap: true }, [
        { ...OPEN, visibility: TileVisibility.Unexplored },
        {},
        {},
        {},
      ]),
      0,
      VIEWER,
    );
    expect(view.details.visibility).toBe(TileVisibility.Visible);
    expect(view.slot).toMatchObject({ reason: "No outpost can stand here: it is out of sight." });
  });

  it("is refused next to a rival's unit, not next to the nation's own", () => {
    const beside = (unit: TestTile) => reasonOn(OPEN, NO_OUTPOSTS, [unit, {}, {}]);
    expect(beside({ owner: RIVAL, unit: true })).toBe("No outpost can stand here: a rival's unit is too close.");
    expect(beside({ owner: VIEWER, unit: true })).toBe("open");
    // on the map's other edge, which is next to it: it wraps around
    expect(reasonOn(OPEN, NO_OUTPOSTS, [{}, {}, { owner: RIVAL, unit: true }])).toContain("too close");
    expect(reasonOn(OPEN, NO_OUTPOSTS, [{}, { owner: RIVAL, unit: true }, {}]), "two tiles away").toBe("open");
  });

  describe("around a settlement", () => {
    const tooClose = "a settlement is next to it";
    /** The slot `distance` tiles east of a settlement, on a map too wide for the way round to be shorter. */
    const east = (distance: number, owner = VIEWER, offers = [offerOf(0, [1])], ground: TestTile = OPEN) => {
      const row: TestTile[] = Array.from({ length: 8 }, () => OPEN);
      row[0] = { owner, settlement: true };
      row[distance] = ground;
      const settlements = [{ id: 0, name: "Landfall", holdings: owner === VIEWER ? holdingsOf() : null }];
      const viewer = { outposts: NO_OUTPOSTS, settlements, districtOffers: owner === VIEWER ? offers : [] };
      return tileViewOf(worldOf(row.length, viewer, row), distance, VIEWER);
    };
    const refused = offerOf(0, [1], { terms: null, refusal: "it has six already" });

    it("is left to its districts on the tiles next to it, a rival's as well", () => {
      expect(east(1).slot, "a district, and that alone").toStrictEqual({ state: "land" });
      expect(east(1).figures.outposts).toBeUndefined();
      expect(east(1, VIEWER, [refused]).slot).toStrictEqual({
        state: "none",
        reason: `No district can be laid out here: it has six already. Nor can an outpost stand here: ${tooClose}.`,
      });
      expect(east(1, RIVAL).slot).toStrictEqual({ state: "none", reason: `No outpost can stand here: ${tooClose}.` });
    });

    it("takes an outpost two tiles away, before its districts come there or once it can have no more", () => {
      expect(east(2).slot).toStrictEqual({ state: "open" });
      expect(east(2, VIEWER, [{ ...refused, sites: [2], rings: 2 }]).slot).toStrictEqual({ state: "open" });
      expect(east(2, RIVAL).slot).toStrictEqual({ state: "open" });
      const unsupplied = { ...OPEN, supplied: false };
      expect(east(2, VIEWER, undefined, unsupplied).slot).toStrictEqual({
        state: "none",
        reason:
          "The tiles next to Landfall come first for its districts. Nor can an outpost stand here: it is out of supply.",
      });
    });

    it("takes either a district or an outpost there, once its districts do", () => {
      const both = [{ ...offerOf(0, [2]), rings: 2 }];
      const { slot, figures } = east(2, VIEWER, both);
      expect(slot).toStrictEqual({ state: "land" });
      expect(figures.district?.settlement).toBe(0);
      expect(figures.outposts?.map(({ template }) => template)).toStrictEqual(["post", "node"]);
      const outOfSupply = east(2, VIEWER, both, { ...OPEN, supplied: false });
      expect(outOfSupply.figures.district).toBeDefined();
      expect(outOfSupply.figures.outposts).toBeUndefined();
    });

    it("takes no outpost where a district is laid out", () => {
      const { slot, details } = east(2, VIEWER, [], { ...OPEN, owner: VIEWER, district: "laid out" });
      expect(slot).toStrictEqual({ state: "free" });
      expect(details.outpostSite?.refusal).toBe("a district is laid out on it");
    });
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

describe("ground next to an outpost", () => {
  const node = (state = 0, owner = VIEWER): TestTile => ({ owner, building: [NODE, state === 0 ? 1 : 0, state, 0, 0] });
  /** The empty tile next to `outpost`, two tiles from the next one on the row. */
  const next = (outpost: TestTile, outposts: Partial<OutpostsMeta> = {}, others: TestTile[] = [{}, {}, {}]) =>
    viewOf(OPEN, { ...NO_OUTPOSTS, ...outposts }, [outpost, ...others]);
  const offered = ({ figures }: ReturnType<typeof next>) =>
    figures.outposts?.map(({ template, refusal }) => [template, refusal]);

  it("takes what goes with it first, at its own price, then outposts", () => {
    const view = next(node(), { surcharge: { credits: 50 } });
    expect(offered(view)).toStrictEqual([
      ["silo", undefined],
      ["post", undefined],
      ["node", undefined],
    ]);
    expect(view.figures.outposts?.[0]).toMatchObject({ cost: { credits: 200 }, turns: 3, stores: { oil: 150 } });
  });

  it("says what is in the way of it, and still takes an outpost", () => {
    const building = next(node(UnderConstruction));
    expect(offered(building)?.[0]).toStrictEqual(["silo", "the outpost next to the tile is still being built"]);
    expect(building.slot).toStrictEqual({ state: "open" });

    // on the tile past the node, and going with it
    const silo: TestTile = { owner: VIEWER, building: [SILO, 1, 0, 0, 0] };
    const taken = next(node(), { hosts: { 1: 0 } }, [silo, {}, {}]);
    expect(offered(taken)?.[0]).toStrictEqual(["silo", "the outpost next to the tile has one already"]);
    const free = next(node(), { hosts: { 1: 7 } }, [silo, {}, {}]);
    expect(offered(free)?.[0], "that one goes with another").toStrictEqual(["silo", undefined]);
  });

  it("takes it where the nation can have no more outposts, but nowhere an outpost could not stand", () => {
    const refused = next(node(), { surcharge: null, refusal: "it has six already" });
    expect(refused.slot).toStrictEqual({ state: "open" });
    expect(offered(refused)).toStrictEqual([["silo", undefined]]);
    expect(reasonOn({ supplied: false }, NO_OUTPOSTS, [node(), {}, {}])).toContain("it is out of supply");
  });

  it("offers it next to the viewer's own outposts of its kind alone", () => {
    const kinds = (view: ReturnType<typeof next>) => offered(view)?.map(([template]) => template);
    expect(kinds(next({ owner: VIEWER, building: [POST, 1, 0, 0, 0] }))).toStrictEqual(["post", "node"]);
    expect(kinds(next(node(0, RIVAL)))).toStrictEqual(["post", "node"]);
    expect(kinds(next({}, {}, [node(), {}, {}])), "two tiles away").toStrictEqual(["post", "node"]);
  });

  it("holds a building that names its outpost, and what it stores at each level", () => {
    const silo: TestTile = { owner: VIEWER, building: [SILO, 1, 0, 0, 0] };
    const { details, slot, figures } = viewOf(silo, { ...NO_OUTPOSTS, hosts: { 0: 1 } }, [node(), {}, {}]);
    expect(slot.state).toBe("built");
    expect(details.building).toMatchObject({ outpost: false, beside: "node" });
    expect(figures).toMatchObject({ stores: { oil: 150 }, upgrade: { stores: { oil: 300 } } });
    expect(viewOf(node()).details.building?.beside).toBeNull();
    expect(viewOf(node()).figures).not.toHaveProperty("stores");
  });
});

describe("a building with no room for what it makes", () => {
  const mine: TestTile = { owner: VIEWER, building: [MINE, 1, 0, 0, 0], deposit: ["metals", 2] };
  const full = (quantity: number, income: number, limit: number | null = 40, tile = mine) => {
    const resources = [{ resource: "metals" as const, quantity, income, depletion: 0, limit }];
    return tileViewOf(worldOf(2, { resources }, [tile, {}]), 0, VIEWER).figures.full;
  };

  it("is told once the stock is full and nothing more comes in", () => {
    expect(full(40, 0)).toStrictEqual(["metals"]);
    expect(full(55, 0), "more than fits, a store being switched off").toStrictEqual(["metals"]);
    expect(full(35, 5)).toBeUndefined();
    expect(full(40, 3), "the turn uses some of it").toBeUndefined();
    expect(full(40, 0, null), "no limit").toBeUndefined();
  });

  it("is not one that makes electricity", () => {
    const plant: TestTile = { owner: VIEWER, building: [MINE + 1, 1, 0, 0, 0] };
    expect(full(40, 0, 40, plant)).toBeUndefined();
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

  it("leaves out a unit in supply that goes without its pay", () => {
    const unit: TestTile = { owner: VIEWER, unit: true, turnsUnsupplied: 2 };
    const payroll = { paid: {}, unpaid: [0, 1], short: [] };
    const world = worldOf(2, { payroll }, [{ ...unit, supplied: true }, unit]);
    expect(supplyMarksOf(world)).toStrictEqual([{ tile: 1, kind: "unit" }]);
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
