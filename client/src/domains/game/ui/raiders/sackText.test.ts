import { describe, expect, it } from "vitest";

import { sackLines } from "./sackText";

describe("what a sack cost", () => {
  it("is its people, what was stolen and the buildings that are gone", () => {
    const razed = ["Workshop", "Farm", "Farm"];
    expect(sackLines({ left: 600, stolen: { metals: 147, credits: 1640, oil: 0 }, razed })).toStrictEqual([
      { name: "People", figure: "−600" },
      { name: "Credits", figure: "−1,640" },
      { name: "Metals", figure: "−147" },
      { name: "Workshop", figure: "Razed" },
      { name: "Farm", figure: "2 razed" },
    ]);
  });

  it("may be nothing, in a settlement that had nothing", () => {
    expect(sackLines({ left: 0, stolen: {}, razed: [] })).toStrictEqual([{ name: "Losses", figure: "None" }]);
  });
});
