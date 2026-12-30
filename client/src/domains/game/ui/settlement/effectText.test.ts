import { describe, expect, it } from "vitest";

import { RESOURCES, isStored } from "../../resources";
import type { EffectMeta } from "../../session/protocol";
import { effectLines } from "./effectText";

const by = (figure: EffectMeta["figure"], of: EffectMeta["of"], percent: number, units = 0): EffectMeta => ({
  figure,
  of,
  percent,
  units,
});
/** What effects read as, and whether each line is good news. */
const read = (...effects: EffectMeta[]) =>
  effectLines(effects).map(({ change, what, good }) => `${good ? "good" : "bad"}: ${change} ${what}`);

describe("what effects do, in words", () => {
  it("says a share, or so many units, of what the figure is", () => {
    expect(read(by("production", "metals", 20))).toStrictEqual(["good: +20% metals from its buildings"]);
    expect(read(by("production", "electricity", 0, 1))).toStrictEqual([
      "good: +1 electricity from each building that makes some",
    ]);
    expect(read(by("growth", null, 0, 1), by("sight", null, 0, 2))).toStrictEqual([
      "good: +1 point of growth each turn",
      "good: +2 tiles of sight",
    ]);
    expect(read(by("supply", null, 0, 2), by("housing", null, 15))).toStrictEqual([
      "good: +2 reach of its supply",
      "good: +15% housing",
    ]);
  });

  it("tells good news from bad by what the figure is, not by its sign", () => {
    expect(read(by("maintenance", "credits", -20))).toStrictEqual(["good: −20% credits to run its buildings"]);
    expect(read(by("leaving", null, -50))).toStrictEqual(["good: −50% people leaving in hard times"]);
    expect(read(by("electricity", null, 0, -1))).toStrictEqual(["good: −1 electricity for the settlement itself"]);
    expect(read(by("taxes", null, -10))).toStrictEqual(["bad: −10% taxes"]);
  });

  it("puts on one line what moves alike, and on two what does not", () => {
    expect(read(by("meals", "water", 10), by("meals", "food", 10))).toStrictEqual([
      "bad: +10% water and food for its people",
    ]);
    expect(read(...RESOURCES.filter(isStored).map((of) => by("production", of, 15)))).toStrictEqual([
      "good: +15% everything but electricity and research from its buildings",
    ]);
    const all = RESOURCES.map((of) => by("production", of, 15));
    expect(read(...all)).toStrictEqual(["good: +15% everything from its buildings"]);
    expect(read(...all.filter(({ of }) => of !== "electricity"))).toStrictEqual([
      "good: +15% everything but electricity from its buildings",
    ]);
    expect(read(by("cost", "buildings", 10), by("cost", "levels", 10), by("cost", "districts", -25))).toStrictEqual([
      "bad: +10% cost of buildings and its next level",
      "good: −25% cost of districts",
    ]);
    const works = ["buildings", "districts", "levels"] as const;
    expect(read(...works.map((of) => by("turns", of, 0, -1)))).toStrictEqual(["good: −1 turn for all works"]);
  });

  it("says both when a figure moves by a share and by units", () => {
    expect(read(by("taxes", null, 10, 2))).toStrictEqual(["good: +10% taxes", "good: +2 taxes"]);
  });
});
