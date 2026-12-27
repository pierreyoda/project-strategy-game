import { describe, expect, test } from "vitest";

import { DUELISTS, DUEL_MAP, MAX_SEED, type PlanetSettings, validatePlanetSettings } from "./planetGenerator";

const PLANET: PlanetSettings = {
  seed: 3,
  columns: 60,
  rows: 40,
  oceanCoverage: 0.575,
  nations: 8,
  layout: "planet",
};

describe("validatePlanetSettings", () => {
  test("takes any number of nations on a planet", () => {
    expect(validatePlanetSettings(PLANET)).toBeNull();
    expect(validatePlanetSettings({ ...PLANET, nations: 1 })).toBeNull();
  });

  test("takes two nations in a duel, and no other number", () => {
    const duel: PlanetSettings = { ...PLANET, layout: "duel" };
    expect(validatePlanetSettings({ ...duel, nations: DUELISTS })).toBeNull();
    expect(validatePlanetSettings({ ...duel, nations: 1 })).toBe("A duel is fought by 2 nations.");
    expect(validatePlanetSettings({ ...duel, nations: 3 })).toBe("A duel is fought by 2 nations.");
  });

  test("takes the map a new game is played on", () => {
    expect(validatePlanetSettings({ ...PLANET, ...DUEL_MAP })).toBeNull();
  });

  test("refuses what the generator would", () => {
    expect(validatePlanetSettings({ ...PLANET, seed: MAX_SEED + 1 })).not.toBeNull();
    expect(validatePlanetSettings({ ...PLANET, columns: 0 })).not.toBeNull();
    expect(validatePlanetSettings({ ...PLANET, oceanCoverage: Number.NaN })).not.toBeNull();
  });
});
