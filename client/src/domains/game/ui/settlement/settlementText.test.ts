import { describe, expect, it } from "vitest";

import type { PeopleMeta } from "../../session/protocol";
import { SettlementStage } from "../../../map/entities";
import { capText, districtsText, growthText, raiseRefusal } from "./settlementText";

describe("what becomes of a settlement's people, in words", () => {
  const growth = (people: Partial<PeopleMeta>) =>
    growthText({ count: 800, change: 0, wants: [], starving: false, ...people });

  it("says what more would come with, or what keeps anybody from coming", () => {
    expect(growth({ change: 32 })).toStrictEqual({ text: "Nothing keeps more from coming.", tone: "good" });
    expect(growth({ change: 10, wants: ["food"] })).toStrictEqual({
      text: "More would come with more food to spare.",
      tone: "warning",
    });
    expect(growth({ wants: ["water", "housing"] }).text).toBe(
      "Nobody more comes for want of water to spare and housing.",
    );
    expect(growth({ wants: ["electricity"] }).text).toBe("Nobody more comes for want of electricity.");
  });

  it("says why they leave", () => {
    expect(growth({ change: -40, wants: ["food"], starving: true })).toStrictEqual({
      text: "Not enough food for all of them: some leave each turn until there is for the rest.",
      tone: "danger",
    });
    expect(growth({ change: -40, wants: ["housing"] })).toMatchObject({
      text: "There are more of them than it houses: some leave each turn.",
      tone: "danger",
    });
    expect(growth({ count: 0 }).text).toBe("Nobody lives here.");
  });
});

describe("why a settlement raises no division, in words", () => {
  const recruits = { count: 1200, kept: 1000 };
  const raising = { type: "infantry_division", turnsLeft: 2, turnsTotal: 5, endsTurn: 9 };
  const lacking = { vehicles: 15 };

  it("is its level, then the one it raises, then its people, then what it is paid with", () => {
    const foothold = { raising: null, recruits: null, from: SettlementStage.Colony };
    expect(raiseRefusal(foothold, { missing: 1000, lacking })).toBe("It takes a colony");
    expect(raiseRefusal({ ...foothold, from: null }, { missing: 1000, lacking })).toBe("It raises no division");
    expect(raiseRefusal({ raising, recruits, from: null }, { missing: 800, lacking })).toBe("It raises one at a time");
    const idle = { raising: null, recruits, from: null };
    expect(raiseRefusal(idle, { missing: 1800, lacking })).toBe("It takes 1,800 more people");
    expect(raiseRefusal(idle, { missing: 0, lacking })).toBe("It takes 15 more vehicles");
    expect(raiseRefusal(idle, { missing: 0, lacking: {} })).toBeNull();
  });
});

describe("a settlement's districts, in words", () => {
  it("are at most so many at a level, or so many more with its people", () => {
    expect(capText({ from: 4, to: 6, per: 1500 })).toBe("4 to 6");
    expect(capText({ from: 4, to: 4, per: 1 })).toBe("4");
  });

  it("are counted against how many it can have, unless its land runs out first", () => {
    const districts = { total: 3, free: 1, underWay: 1, most: null };
    expect(districtsText(districts)).toBe("3 · 1 free · 1 under way");
    expect(districtsText({ ...districts, most: 4 })).toBe("3 of 4 · 1 free · 1 under way");
    expect(districtsText({ total: 0, free: 0, underWay: 0, most: null })).toBe("None");
    expect(districtsText({ total: 0, free: 0, underWay: 0, most: 2 })).toBe("0 of 2");
  });
});
