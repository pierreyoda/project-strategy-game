import { describe, expect, it } from "vitest";

import { experienceOf } from "./experience";
import { TIERS } from "./testWorld";

const [GREEN, HARDENED, VETERAN, ELITE] = TIERS;
const offer = (experience: number) => ({ refusal: null, cost: {}, people: 100, experience, lacking: [] });

describe("the experience of a unit", () => {
  it("is told from where its tier began to where the next does", () => {
    expect(experienceOf(TIERS, { tier: HARDENED, experience: 42 }, null)).toStrictEqual({
      tier: HARDENED,
      next: VETERAN,
      learned: 12,
      asked: 50,
      dilution: null,
    });
    expect(experienceOf(TIERS, { tier: GREEN, experience: 0 }, null)).toMatchObject({ learned: 0, asked: 30 });
  });

  it("has nowhere to go past the last tier", () => {
    expect(experienceOf(TIERS, { tier: ELITE, experience: 200 }, null)).toMatchObject({
      next: null,
      learned: 1,
      asked: 1,
    });
  });

  it("tells what recruits would take away, and whether it costs the unit its tier", () => {
    const diluted = (experience: number, left: number) =>
      experienceOf(TIERS, { tier: VETERAN, experience }, offer(left))?.dilution;
    expect(diluted(100, 94)).toStrictEqual({ points: 6, tier: null });
    expect(diluted(82, 77)).toStrictEqual({ points: 5, tier: HARDENED });
    const refused = experienceOf(TIERS, { tier: VETERAN, experience: 82 }, { refusal: "out of supply" });
    expect(refused?.dilution).toBeNull();
  });

  it("is nothing in a scenario without tiers", () => {
    expect(experienceOf([], { tier: null, experience: 0 }, null)).toBeNull();
  });
});
