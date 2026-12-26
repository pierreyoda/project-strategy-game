import { describe, expect, it } from "vitest";

import { TerrainKind } from "../../map/terrain";
import { BuildingState, type SettlementHoldings, type SettlementMeta } from "../session/protocol";
import { NO_GRID } from "./grid";
import { ringTilesOf, settlementViewOf } from "./settlement";
import {
  COLONY,
  MINE,
  FOOTHOLD,
  PLANT,
  RIVAL,
  type TestTile,
  type TestViewer,
  VIEWER,
  holdingsOf,
  peopleOf,
  worldOf,
} from "./testWorld";

const COLUMNS = 6;
const ROWS = 5;
const at = (col: number, row: number) => row * COLUMNS + col;

/** A world of the viewer's land, but for the tiles given by index. */
const land = (tiles: Record<number, TestTile>, viewer: TestViewer = {}) =>
  worldOf(
    COLUMNS,
    viewer,
    Array.from({ length: COLUMNS * ROWS }, (_, index) => ({ owner: VIEWER, ...tiles[index] })),
  );

const settled = (tile: number, name: string, holdings: Partial<SettlementHoldings> = {}): SettlementMeta => ({
  id: tile,
  name,
  holdings: holdingsOf(holdings),
});

describe("the ring of a settlement", () => {
  const ringOf = (col: number, row: number) => ringTilesOf(land({}), at(col, row));

  it("is its own tile, then those around it clockwise from the north-east", () => {
    expect(ringOf(2, 2)).toStrictEqual([
      { tile: at(2, 2), edge: null },
      { tile: at(2, 1), edge: 0 },
      { tile: at(3, 2), edge: 1 },
      { tile: at(2, 3), edge: 2 },
      { tile: at(1, 3), edge: 3 },
      { tile: at(1, 2), edge: 4 },
      { tile: at(1, 1), edge: 5 },
    ]);
  });

  it("goes on across the seam where the map wraps around", () => {
    expect(ringOf(0, 2).map(({ tile }) => tile)).toStrictEqual([
      at(0, 2),
      at(0, 1),
      at(1, 2),
      at(0, 3),
      at(5, 3),
      at(5, 2),
      at(5, 1),
    ]);
  });

  it("leaves out what is beyond a pole, the others keeping their edge", () => {
    expect(ringOf(2, 0).map(({ edge }) => edge)).toStrictEqual([null, 1, 2, 3, 4]);
    expect(ringOf(2, ROWS - 1).map(({ edge }) => edge)).toStrictEqual([null, 0, 1, 4, 5]);
  });
});

describe("what the dock shows of a settlement", () => {
  const seat: TestTile = { settlement: true };
  const SEAT = at(2, 2);

  it("is nothing for a rival's, an unknown one, or one that is gone", () => {
    const rival = { id: SEAT, name: "Meridian", holdings: null };
    const world = land({ [SEAT]: { settlement: true, owner: RIVAL } }, { settlements: [rival] });
    expect(settlementViewOf(world, SEAT)).toBeNull();
    expect(settlementViewOf(world, 99)).toBeNull();
    expect(settlementViewOf(land({}, { settlements: [settled(SEAT, "Landfall")] }), SEAT)).toBeNull();
  });

  it("is its seven tiles, whatever they are", () => {
    const world = land(
      {
        [SEAT]: seat,
        [at(3, 2)]: { terrain: TerrainKind.ShallowWater },
        [at(1, 2)]: { owner: RIVAL },
        [at(2, 1)]: { district: "laid out" },
      },
      {
        districtOffers: [
          { settlement: SEAT, terms: { cost: { credits: 100 }, turns: 2 }, refusal: null, housing: 500 },
        ],
        settlements: [settled(SEAT, "Landfall", { districts: [{ tile: at(2, 1), turnsLeft: 0, turnsTotal: 0 }] })],
      },
    );
    const view = settlementViewOf(world, SEAT);
    expect(view).toMatchObject({ id: SEAT, name: "Landfall", stage: 0, tile: SEAT, dark: false });
    expect(view?.ring.map(({ edge, slot }) => [edge, slot.state])).toStrictEqual([
      [null, "settlement"],
      [0, "free"],
      [1, "none"],
      [2, "land"],
      [3, "land"],
      [4, "foreign"],
      [5, "land"],
    ]);
  });

  it("counts its districts: those free to build on, and those being laid out", () => {
    const districts = [
      { tile: at(2, 1), turnsLeft: 0, turnsTotal: 0 },
      { tile: at(3, 2), turnsLeft: 0, turnsTotal: 0 },
      { tile: at(2, 3), turnsLeft: 2, turnsTotal: 3 },
    ];
    const world = land(
      {
        [SEAT]: seat,
        [at(2, 1)]: { district: "laid out", building: [PLANT, 1, 0, 0, 0] },
        [at(3, 2)]: { district: "laid out" },
        [at(2, 3)]: { district: "under way" },
      },
      { settlements: [settled(SEAT, "Landfall", { districts })] },
    );
    expect(settlementViewOf(world, SEAT)?.districts).toStrictEqual({ total: 3, free: 1, underWay: 1, most: 2 });
  });

  it("says how many districts its level lets it have, unless its land runs out first", () => {
    const most = (level: SettlementHoldings["level"], offer: boolean) => {
      const world = land(
        // the rest of its ring is a rival's
        {
          ...Object.fromEntries([at(3, 2), at(2, 3), at(1, 3), at(1, 2)].map((tile) => [tile, { owner: RIVAL }])),
          [SEAT]: seat,
        },
        {
          districtOffers: offer
            ? [{ settlement: SEAT, terms: { cost: {}, turns: 1 }, refusal: null, housing: 500 }]
            : [{ settlement: SEAT, terms: null, refusal: "no", housing: 500 }],
          settlements: [settled(SEAT, "Landfall", { level })],
        },
      );
      return settlementViewOf(world, SEAT)?.districts.most;
    };
    expect(most(FOOTHOLD, true), "room for the two of a foothold").toBe(2);
    expect(most(COLONY, true), "but not for the four of a colony").toBeNull();
    expect(most(COLONY, false)).toBeNull();
  });

  it("tells its people's share of the turn from its own", () => {
    const changes = { credits: 2, food: -1 };
    const world = land(
      { [SEAT]: seat },
      { settlements: [settled(SEAT, "Landfall", { people: peopleOf({ count: 800, change: 32, changes }) })] },
    );
    const view = settlementViewOf(world, SEAT);
    expect(view?.balance.rows.map(({ name, changes }) => [name, changes])).toStrictEqual([
      ["Its people", changes],
      ["Landfall itself", { electricity: -1 }],
    ]);
    expect(view?.balance.total).toStrictEqual({ credits: 2, food: -1, electricity: -1 });
    expect(view).toMatchObject({ people: { count: 800, change: 32 }, level: FOOTHOLD, raise: { missing: 200 } });
  });

  it("leaves a shared tile's building to the settlement it belongs to, both rings showing it", () => {
    const between = at(3, 2);
    const other = at(4, 2);
    const world = land(
      {
        [SEAT]: seat,
        [other]: seat,
        [between]: { deposit: ["metals", 2], building: [MINE, 1, 0, 0, 0] },
      },
      {
        settlements: [
          settled(SEAT, "Landfall"),
          settled(other, "Meridian", { buildings: [{ id: 0, changes: { metals: 5 } }] }),
        ],
      },
    );
    const [landfall, meridian] = [settlementViewOf(world, SEAT), settlementViewOf(world, other)];
    for (const view of [landfall, meridian]) {
      expect(view?.ring.find(({ details }) => details.index === between)?.slot.state).toBe("built");
    }
    expect(landfall?.balance.rows.map(({ building }) => building)).toStrictEqual([null]);
    expect(meridian?.balance.rows.map(({ building }) => building)).toStrictEqual([0, null]);
  });

  it("adds up what the simulation forecasts of each building and of itself", () => {
    const { UnderConstruction, SwitchedOff } = BuildingState;
    const world = land(
      {
        [SEAT]: seat,
        [at(2, 1)]: { building: [MINE, 1, 0, 0, 0] },
        [at(1, 2)]: { building: [MINE, 1, 0, 0, 0] },
        [at(3, 2)]: { building: [MINE, 1, SwitchedOff, 0, 0] },
        [at(1, 3)]: { building: [PLANT, 0, UnderConstruction, 1, 2] },
      },
      {
        grid: { ...NO_GRID, short: [1], dark: [SEAT] },
        settlements: [
          settled(SEAT, "Landfall", {
            buildings: [
              { id: 0, changes: { credits: -3, metals: 5, electricity: -1 } },
              { id: 1, changes: { electricity: -1 } },
              { id: 2, changes: {} },
              { id: 3, changes: {} },
            ],
          }),
        ],
      },
    );
    const view = settlementViewOf(world, SEAT);
    expect(view?.dark).toBe(true);
    expect(view?.balance.rows.map(({ at: place, note }) => [place && [place.col, place.row], note])).toStrictEqual([
      [[2, 1], null],
      [[1, 2], "without electricity"],
      [[3, 2], "switched off"],
      [[1, 3], "being built"],
      [null, null],
    ]);
    expect(view?.balance.rows.at(-1)).toMatchObject({ name: "Landfall itself", changes: { electricity: -1 } });
    // in the toolbar's order, and only what something changes
    expect(view?.balance.resources).toStrictEqual(["credits", "electricity", "metals"]);
    expect(view?.balance.total).toStrictEqual({ credits: -3, electricity: -3, metals: 5 });
  });
});
