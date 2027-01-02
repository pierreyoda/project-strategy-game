import { describe, expect, it } from "vitest";

import { experienceOf } from "../state/experience";
import { TIERS } from "../state/testWorld";
import { aheadText, bonusTexts, dilutionText } from "./experienceText";

const [GREEN, HARDENED, VETERAN, ELITE] = TIERS;

describe("what is said of experience", () => {
  it("lists what a tier gives", () => {
    expect(bonusTexts(GREEN.bonuses)).toStrictEqual([]);
    expect(bonusTexts(HARDENED.bonuses)).toStrictEqual([
      "attack odds +1",
      "1 more suppressed company recovered a turn",
    ]);
    expect(bonusTexts(ELITE.bonuses)).toStrictEqual([
      "attack odds +3",
      "defence odds +1",
      "1 more suppressed company recovered a turn",
      "movement +1",
      "digs in as soon as it stops",
      "30% likelier to attack again",
      "holds out 1 turn longer without supply",
    ]);
  });

  it("tells how far the next tier is", () => {
    expect(aheadText(experienceOf(TIERS, { tier: HARDENED, experience: 42 }, null)!)).toBe("38 XP to Veteran");
    expect(aheadText(experienceOf(TIERS, { tier: ELITE, experience: 200 }, null)!)).toBe("Maximum rank");
  });

  it("tells what recruits cost", () => {
    expect(dilutionText({ points: 6, tier: null })).toBe("6 experience lost");
    expect(dilutionText({ points: 5, tier: VETERAN })).toBe("5 experience lost, back to veteran");
  });
});
