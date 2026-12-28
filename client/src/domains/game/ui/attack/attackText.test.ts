import { describe, expect, it } from "vitest";

import { oddsText, oddsTone } from "../../../map/attackLook";
import type { AttackForecast } from "../../session/protocol";
import { factorName, fatesOf, likeliest, refusalText, remarksOf } from "./attackText";

const FORECAST: AttackForecast = {
  odds: 1,
  factors: [],
  attack: 20,
  defence: 10,
  attackerLoses: [],
  defenderLoses: [],
  destroyed: 0,
  fallsBack: 66,
  overruns: 0,
  worn: 0,
  cornered: false,
};

describe("what is said of an attack", () => {
  it("is the odds, signed, and how good they are", () => {
    expect([2, 0, -3].map(oddsText)).toStrictEqual(["+2", "0", "−3"]);
    expect([2, 0, -3].map(oddsTone)).toStrictEqual(["success", "warning", "danger"]);
  });

  it("is what moves them, tanks both ways", () => {
    expect(factorName({ factor: "dug_in", shift: -1 })).toBe("Dug in");
    expect(factorName({ factor: "armor", shift: 2 })).toBe("Tanks");
    expect(factorName({ factor: "armor", shift: -1 })).toBe("Tanks on rough ground");
  });

  it("is what is most likely lost, the least of two as likely", () => {
    const chance = (companies: number, percent: number) => ({ companies, percent });
    expect(likeliest([chance(0, 6), chance(1, 88), chance(2, 6)])).toBe(1);
    expect(likeliest([chance(1, 50), chance(2, 50)])).toBe(1);
    expect(likeliest([])).toBe(0);
  });

  it("is what becomes of the defender, for 100 percent in all", () => {
    const fates = (overrides: Partial<AttackForecast>) =>
      fatesOf({ ...FORECAST, ...overrides }).map(({ label, percent }) => [label, percent]);
    expect(fates({})).toStrictEqual([
      ["Falls back", 66],
      ["Holds", 34],
    ]);
    expect(fates({ fallsBack: 0 })).toStrictEqual([["Holds", 100]]);
    expect(fates({ destroyed: 40, fallsBack: 60, cornered: true })).toStrictEqual([
      ["Destroyed", 40],
      ["All suppressed", 60],
    ]);
  });

  it("is what else weighs on it, when anything does", () => {
    expect(remarksOf(FORECAST, 0)).toStrictEqual([]);
    expect(remarksOf(FORECAST, 1)).toStrictEqual(["It moves no more this turn once it has attacked."]);
    const remarks = remarksOf({ ...FORECAST, worn: 3, cornered: true, overruns: 10 }, 0);
    expect(remarks).toHaveLength(3);
    expect(remarks[0]).toContain("cost it 3 companies: 3 more to the odds of driving it off.");
    expect(refusalText("the unit has attacked already this turn")).toBe("The unit has attacked already this turn.");
  });
});
