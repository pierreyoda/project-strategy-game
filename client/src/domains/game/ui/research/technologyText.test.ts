import { describe, expect, it } from "vitest";

import type { TechnologyMeta } from "../../session/protocol";
import { technologies, templates } from "./researchSamples";
import { costText, gainsOf, pointsText, turnsText } from "./technologyText";

const gains = (name: string) =>
  gainsOf(
    templates,
    technologies.find((technology) => technology.name === name)!,
  );
/** What each thing a technology brings reads as, with its figures. */
const read = (name: string) =>
  gains(name).map(
    ({ name, note, figures }) => `${name}, ${note}: ${figures.map(({ icon, text }) => `${icon} ${text}`).join(", ")}`,
  );

describe("what a technology brings, in words", () => {
  it("says what a level makes against the one below", () => {
    expect(read("Mechanized mining")).toStrictEqual(["Mine, Level 2: metals 5 → 8"]);
    expect(read("Scientific method")).toStrictEqual(["Research lab, New building: research +5"]);
    expect(read("High-rises")).toStrictEqual(["Habitat, Level 3: population 5,000 → 10,000"]);
    expect(read("Supply corps")).toStrictEqual(["Logistics node, Level 2: supply 5 → 8"]);
    expect(read("Fuel depots")).toStrictEqual(["Oil silo, Level 2: oil 150 → 300"]);
  });

  it("says what a division is worth, and what a bonus moves", () => {
    expect(read("Heavy armor")).toStrictEqual(["Heavy tank division, New division: attack 6, defense 4, movement 2"]);
    expect(read("Census")).toStrictEqual(["Taxes, For the whole nation: credits +5%"]);
    expect(read("Preventive medicine")).toStrictEqual(["Growth each turn, For the whole nation: population +1 point"]);
    expect(read("Urban planning")).toStrictEqual(["Cost of districts, For the whole nation: district −10%"]);
  });

  it("says all of what one brings several things, what it unlocks first", () => {
    const { effects } = technologies.find(({ name }) => name === "Urban planning")!;
    const several: TechnologyMeta = { ...technologies.find(({ name }) => name === "Irrigation")!, effects };
    const short = gainsOf(templates, several).map(({ short }) => short);
    expect(short).toStrictEqual(["Farm 2", "−10% cost of districts"]);
  });

  it("is short on a card", () => {
    const short = (name: string) => gains(name).map(({ short }) => short);
    expect(short("Irrigation")).toStrictEqual(["Farm 2"]);
    expect(short("Scientific method")).toStrictEqual(["Research lab"]);
    expect(short("Optics")).toStrictEqual(["+1 tile of sight"]);
  });

  it("shows what a scenario names that the client has never heard of", () => {
    const unknown: TechnologyMeta = {
      ...technologies[0],
      unlocks: [
        { type: "building", template: "moon_base", level: 2 },
        { type: "unit", template: "laser_division" },
      ],
    };
    expect(gainsOf(templates, unknown)).toMatchObject([
      { name: "moon_base", note: "Level 2", sprite: null, figures: [] },
      { name: "Unknown unit", sprite: null, figures: [] },
    ]);
  });

  it("counts turns and points", () => {
    expect([null, 1, 1200].map(turnsText)).toStrictEqual(["—", "1 turn", "1,200 turns"]);
    expect([pointsText(0, 15), pointsText(45.5, 1300)]).toStrictEqual(["0 / 15", "45.5 / 1,300"]);
    const tier = (tier: number) => costText(technologies.filter((technology) => technology.tier === tier));
    expect([tier(1), tier(5)]).toStrictEqual(["10 to 15 points", "220 points"]);
  });
});
