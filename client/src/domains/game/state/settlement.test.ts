import { describe, expect, it } from "vitest";

import { TerrainKind } from "../../map/terrain";
import { BuildingState, type SettlementHoldings, type SettlementMeta } from "../session/protocol";
import { NO_GRID } from "./grid";
import { settlementViewOf } from "./settlement";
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
  offerOf,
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

  it("is its seven tiles to begin with, whatever they are", () => {
    const world = land(
      {
        [SEAT]: seat,
        [at(3, 2)]: { terrain: TerrainKind.ShallowWater },
        [at(1, 2)]: { owner: RIVAL },
        [at(2, 1)]: { district: "laid out" },
      },
      {
        capital: SEAT,
        districtOffers: [offerOf(SEAT, [at(2, 3), at(1, 3), at(1, 1)])],
        settlements: [settled(SEAT, "Landfall", { districts: [{ tile: at(2, 1), turnsLeft: 0, turnsTotal: 0 }] })],
      },
    );
    const view = settlementViewOf(world, SEAT);
    expect(view).toMatchObject({ id: SEAT, name: "Landfall", stage: 0, capital: true, tile: SEAT, dark: false });
    expect(view?.ring[0].details.settlement).toStrictEqual({ id: SEAT, name: "Landfall", stage: 0, capital: true });
    expect(view?.rings).toBe(1);
    expect(view?.ring.map(({ slot }) => slot.state)).toStrictEqual([
      "settlement",
      "free",
      "none",
      "land",
      "land",
      "foreign",
      "land",
    ]);
  });

  it("is the twelve around those as well, once its districts go there", () => {
    const districts = [at(2, 1), at(3, 2), at(2, 3), at(1, 3), at(1, 2), at(1, 1)];
    const site = at(4, 2);
    const world = land(
      {
        [SEAT]: seat,
        ...Object.fromEntries(districts.map((tile) => [tile, { district: "laid out" } satisfies TestTile])),
        // nobody's, which the district would claim
        [site]: { owner: undefined, deposit: ["metals", 2] },
      },
      {
        districtOffers: [offerOf(SEAT, [site], { rings: 2 })],
        settlements: [
          settled(SEAT, "Landfall", {
            districts: districts.map((tile) => ({ tile, turnsLeft: 0, turnsTotal: 0 })),
            mostDistricts: 7,
            moreDistrictsAt: 9000,
          }),
        ],
      },
    );
    const view = settlementViewOf(world, SEAT);
    expect(view?.rings).toBe(2);
    expect(view?.ring).toHaveLength(19);
    const beyond = view?.ring.find(({ details }) => details.index === site);
    expect(beyond?.at).toStrictEqual({ x: 2, y: 0 });
    expect(beyond?.slot.state).toBe("land");
    expect(beyond?.figures.district).toMatchObject({ settlement: SEAT });
    expect(view?.districts).toStrictEqual({ total: 6, free: 6, underWay: 0, most: 7, moreAt: 9000 });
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
      {
        districtOffers: [offerOf(SEAT, [])],
        settlements: [settled(SEAT, "Landfall", { districts, mostDistricts: 4, moreDistrictsAt: null })],
      },
    );
    expect(settlementViewOf(world, SEAT)?.districts).toStrictEqual({
      total: 3,
      free: 1,
      underWay: 1,
      most: 4,
      moreAt: null,
    });
  });

  it("says how many districts it can have, and the people one more takes, unless its land runs out first", () => {
    const counted = (rings: number, sites: number[]) => {
      const world = land(
        { [SEAT]: seat },
        {
          districtOffers: [offerOf(SEAT, sites, { rings })],
          settlements: [settled(SEAT, "Landfall", { level: COLONY, mostDistricts: 4, moreDistrictsAt: 2500 })],
        },
      );
      const { most, moreAt } = settlementViewOf(world, SEAT)!.districts;
      return { most, moreAt };
    };
    const allowed = { most: 4, moreAt: 2500 };
    expect(counted(1, [at(2, 1)]), "one tile left, and a whole ring after it").toStrictEqual(allowed);
    expect(counted(2, [0, 1, 2, 3])).toStrictEqual(allowed);
    expect(counted(2, [0, 1, 2]), "nowhere for the fourth").toStrictEqual({ most: null, moreAt: null });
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
