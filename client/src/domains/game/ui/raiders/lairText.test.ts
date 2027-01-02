import { describe, expect, it } from "vitest";

import { guardsText, levelText, lostText, rewardText, riseText, stolenText, truceText } from "./lairText";

const FINDS = [
  { resource: "credits", amount: 1564, stolen: 164, lost: 0 },
  { resource: "metals", amount: 200, stolen: 0, lost: 50 },
] as const;
const seen = { strength: 320, keeps: 400, risesIn: 18, guards: [] };

describe("a lair's card", () => {
  it("tells what is there from what its raiders stole, and what there is no room for", () => {
    expect(rewardText(FINDS)).toBe("1,400 credits, 200 metals");
    expect(stolenText(FINDS)).toBe("164 credits");
    expect(lostText(FINDS)).toBe("50 metals");
    expect([rewardText([]), stolenText([]), lostText([])]).toStrictEqual([null, null, null]);
  });

  it("counts its guards by their kind", () => {
    const guarded = (guards: { name: string; count: number }[]) => guardsText("Bandit camp", { guards });
    expect(guarded([])).toBe("Nobody");
    expect(
      guarded([
        { name: "Bandit band", count: 2 },
        { name: "Bandit gun trucks", count: 2 },
        { name: "Alien brute", count: 1 },
      ]),
    ).toBe("2 bands, 2 gun trucks, 1 alien brute");
  });

  it("says what becomes of a truce", () => {
    expect([truceText(12), truceText(1)]).toStrictEqual([
      "Ends the truce, 12 turns early",
      "Ends the truce, 1 turn early",
    ]);
  });

  it("says when it rises, unless it does not", () => {
    expect(riseText({ level: 2, seen })).toBe("Rises to III in 18 turns");
    expect(riseText({ level: 1, seen: { ...seen, risesIn: 1 } })).toBe("Rises to II next turn");
    expect(riseText({ level: 3, seen: { ...seen, risesIn: null } })).toBeNull();
    expect(riseText({ level: 2, seen: null }), "out of sight").toBeNull();
    expect(levelText(4)).toBe("4");
  });
});
