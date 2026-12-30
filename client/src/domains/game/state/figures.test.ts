import { describe, expect, it } from "vitest";

import type { BuildingFigures, SettlementHoldings } from "../session/protocol";
import { gridBuildingsOf } from "./grid";
import { MINE, NODE, NO_OUTPOSTS, PLANT, type TestTile, VIEWER, holdingsOf, worldOf } from "./testWorld";
import { tileViewOf } from "./tileDetails";
import { tilesBetween } from "./worldState";

const figures = (overrides: Partial<BuildingFigures>): BuildingFigures => ({
  cost: {},
  turns: 1,
  maintenance: {},
  production: {},
  housing: 0,
  ...overrides,
});

/** A settlement where mines make half as much again and are dear, and one where they cost next to nothing. */
const DRIVEN: Partial<SettlementHoldings> = {
  buildingFigures: {
    mine: [
      figures({ cost: { credits: 220 }, turns: 4, production: { metals: 7.5 }, maintenance: { electricity: 1 } }),
      figures({ cost: { credits: 330 }, turns: 5, production: { metals: 12 }, maintenance: { electricity: 3 } }),
    ],
    plant: [figures({ cost: { metals: 55 }, production: { electricity: 4 } })],
  },
};
const CHEAP: Partial<SettlementHoldings> = {
  buildingFigures: { mine: [figures({ cost: { credits: 1 } }), figures({ cost: { credits: 2 } })] },
};

const seat: TestTile = { owner: VIEWER, settlement: true };
/** A settlement at each end of a row, the first numbered by its tile, 0, and the other 6. */
const rowOf = (
  tiles: Record<number, TestTile>,
  first: Partial<SettlementHoldings> = {},
  other: Partial<SettlementHoldings> = {},
) =>
  worldOf(
    // wide enough for the other way round to be the longer
    16,
    {
      outposts: NO_OUTPOSTS,
      settlements: [
        { id: 0, name: "Landfall", holdings: holdingsOf({ ...DRIVEN, ...first }) },
        { id: 6, name: "Northgate", holdings: holdingsOf({ ...CHEAP, ...other }) },
      ],
    },
    Array.from({ length: 16 }, (_, index) => ({ 0: seat, 6: seat, ...tiles })[index] ?? {}),
  );
const viewAt = (world: ReturnType<typeof rowOf>, tile: number) => tileViewOf(world, tile, VIEWER).figures;

describe("a building's figures", () => {
  it("are those of the nation, out of any settlement", () => {
    const outpost = { supply: 6, sight: 3, opensLand: false, stopsRivals: false, shelters: 0 };
    const own = figures({ cost: { credits: 240 }, outpost });
    const outposts = {
      ...NO_OUTPOSTS,
      buildings: [{ id: 0, changes: {} }],
      buildingFigures: { node: [own, figures({ cost: { credits: 390 }, outpost: { ...outpost, supply: 9 } })] },
    };
    const node: TestTile = { owner: VIEWER, building: [NODE, 1, 0, 0, 0] };
    const built = viewAt(worldOf(1, { outposts }, [node]), 0);
    expect(built).toMatchObject({ outpost, upgrade: { cost: { credits: 390 }, outpost: { supply: 9 } } });
    // and so is what the next one costs, on open land
    const open = viewAt(worldOf(1, { outposts: { ...outposts, surcharge: { credits: 10 } } }, [{ supplied: true }]), 0);
    expect(open.outposts?.find(({ template }) => template === "node")).toMatchObject({
      cost: { credits: 250 },
      outpost,
    });
  });

  it("are those of the settlement it belongs to, however far", () => {
    const mine: TestTile = { owner: VIEWER, deposit: ["metals", 2], building: [MINE, 1, 0, 0, 0] };
    const buildings = [{ id: 0, changes: {} }];
    const landfalls = viewAt(rowOf({ 5: mine }, { buildings }), 5);
    expect(landfalls).toMatchObject({ output: { metals: 7.5 }, upgrade: { cost: { credits: 330 }, turns: 5 } });
    const northgates = viewAt(rowOf({ 5: mine }, {}, { buildings }), 5);
    expect(northgates.upgrade?.cost).toStrictEqual({ credits: 2 });
  });

  it("are, before it is built, those of the settlement that would have it", () => {
    const deposit: TestTile = { owner: VIEWER, deposit: ["metals", 2] };
    const priceAt = (tile: number, first: Partial<SettlementHoldings> = {}, land = deposit) =>
      viewAt(rowOf({ [tile]: land }, first), tile).options?.find(({ template }) => template === "mine")?.cost;
    expect(priceAt(2)).toStrictEqual({ credits: 220 });
    expect(priceAt(4), "nearer the other one").toStrictEqual({ credits: 1 });
    expect(priceAt(3), "as near one as the other").toStrictEqual({ credits: 220 });
    const districts = [{ tile: 5, turnsLeft: 0, turnsTotal: 0 }];
    expect(
      priceAt(5, { districts }, { ...deposit, district: "laid out" }),
      "on a district of the further",
    ).toStrictEqual({ credits: 220 });
  });

  it("are the scenario's for an outpost, which belongs to none", () => {
    const node: TestTile = { owner: VIEWER, building: [NODE, 1, 0, 0, 0] };
    expect(viewAt(rowOf({ 2: node }), 2).upgrade?.cost).toStrictEqual({ credits: 400, metals: 200 });
  });

  it("count on the grid as the settlement has them", () => {
    const plant: TestTile = { owner: VIEWER, district: "laid out", building: [PLANT, 1, 0, 0, 0] };
    const powers = (first: Partial<SettlementHoldings>) =>
      gridBuildingsOf(rowOf({ 1: plant }, first)).map(({ power }) => power);
    expect(powers({ buildings: [{ id: 0, changes: {} }] })).toStrictEqual([4]);
    expect(
      powers({ buildings: [{ id: 0, changes: {} }], buildingFigures: {} }),
      "with nothing to move them",
    ).toStrictEqual([3]);
  });
});

describe("how far tiles are from one another", () => {
  const map = { columns: 10 };
  const at = (col: number, row: number) => row * map.columns + col;

  it("counts the steps from tile to tile, odd rows being half a tile further east", () => {
    expect(tilesBetween(map, at(2, 2), at(2, 2))).toBe(0);
    expect(tilesBetween(map, at(2, 2), at(5, 2))).toBe(3);
    expect(tilesBetween(map, at(2, 2), at(1, 3)), "south-west of an even row").toBe(1);
    expect(tilesBetween(map, at(2, 3), at(1, 4)), "not of an odd one").toBe(2);
    expect(tilesBetween(map, at(2, 0), at(4, 4))).toBe(4);
  });

  it("goes round the map when that is shorter", () => {
    expect(tilesBetween(map, at(0, 2), at(9, 2))).toBe(1);
    expect(tilesBetween(map, at(1, 0), at(8, 1))).toBe(3);
  });
});
