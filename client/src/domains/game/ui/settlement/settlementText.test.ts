import { describe, expect, it } from "vitest";

import type { PeopleMeta } from "../../session/protocol";
import { districtsText, growthText } from "./settlementText";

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

describe("a settlement's districts, in words", () => {
  it("are counted against what its level lets it have, when that is what stops it", () => {
    const districts = { total: 3, free: 1, underWay: 1, most: null };
    expect(districtsText(districts)).toBe("3 · 1 free · 1 under way");
    expect(districtsText({ ...districts, most: 4 })).toBe("3 of 4 · 1 free · 1 under way");
    expect(districtsText({ total: 0, free: 0, underWay: 0, most: null })).toBe("None");
    expect(districtsText({ total: 0, free: 0, underWay: 0, most: 2 })).toBe("0 of 2");
  });
});
