import { describe, expect, it } from "vitest";

import type { SettlementHoldings, SettlementMeta } from "../session/protocol";
import { NO_GRID } from "./grid";
import { constructionsOf } from "./mapEntities";
import { inhabitedOf, nationPeopleOf } from "./people";
import { COLONY, FOOTHOLD, RIVAL, type TestTile, VIEWER, holdingsOf, peopleOf, worldOf } from "./testWorld";

const seat: TestTile = { owner: VIEWER, settlement: true };

/** A row of settlements of the viewer's, one a tile, the last tile a rival's. */
const world = (...holdings: Partial<SettlementHoldings>[]) => {
  const own = holdings.map((some, id): SettlementMeta => ({ id, name: `Town ${id}`, holdings: holdingsOf(some) }));
  const rivals: SettlementMeta = { id: holdings.length, name: "Meridian", holdings: null };
  return worldOf(
    holdings.length + 1,
    { settlements: [...own, rivals], grid: { ...NO_GRID, supply: 4, demand: 1, coming: -1 } },
    [...holdings.map(() => seat), { owner: RIVAL, settlement: true }],
  );
};

describe("raising a settlement", () => {
  const raiseOf = (holdings: Partial<SettlementHoldings>) => inhabitedOf(world(holdings).meta, 0)?.raise;

  it("says how many people it still takes, and what it does to the electricity with the works under way", () => {
    expect(raiseOf({ people: peopleOf({ count: 800 }) })).toStrictEqual({
      next: COLONY,
      missing: 200,
      lacking: [],
      works: null,
      // 3 to spare, a colony draws 2 more than a foothold, and 1 more goes to what is being built
      grid: { from: 3, to: 0 },
    });
    expect(raiseOf({ people: peopleOf({ count: 1200 }) })?.missing).toBe(0);
  });

  it("tells how far its works have come, which the grid already counts", () => {
    const raise = raiseOf({ turnsLeft: 2, turnsTotal: 4 });
    // turn 5: this turn and the next
    expect(raise?.works).toStrictEqual({ turnsLeft: 2, turnsTotal: 4, endsTurn: 6 });
    expect(raise?.grid).toBeUndefined();
  });

  it("is nothing at the last level, and unknown for a rival's", () => {
    expect(raiseOf({ level: COLONY, nextLevel: null })).toBeNull();
    expect(inhabitedOf(world({}).meta, 1)).toBeNull();
  });

  it("shows on the map as works do", () => {
    expect(constructionsOf(world({}, { turnsLeft: 2, turnsTotal: 4 }))).toMatchObject([
      { tile: 1, turnsLeft: 2, turnsTotal: 4 },
    ]);
  });
});

describe("the people of a nation", () => {
  it("are those of all its settlements, and of no rival's", () => {
    const people = nationPeopleOf(
      world(
        {
          level: FOOTHOLD,
          people: peopleOf({
            count: 800,
            change: 32,
            wants: ["housing"],
            housing: { level: 1500, districts: 500, buildings: 2000 },
            changes: { credits: 2, food: -1 },
          }),
        },
        { people: peopleOf({ count: 300, change: -15, wants: ["food", "housing"], changes: { food: -1 } }) },
      ).meta,
    );
    expect(people).toStrictEqual({
      count: 1100,
      change: 17,
      housing: 5500,
      changes: { credits: 2, food: -2 },
      wants: ["housing", "food"],
      settlements: [
        { id: 0, name: "Town 0", count: 800, change: 32 },
        { id: 1, name: "Town 1", count: 300, change: -15 },
      ],
    });
  });

  it("are nobody before a game", () => {
    expect(nationPeopleOf(null)).toMatchObject({ count: 0, settlements: [] });
  });
});
