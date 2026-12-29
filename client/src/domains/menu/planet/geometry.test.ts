import { expect, it } from "vitest";
import { buildPlanet } from "./geometry";

it("emits complete, finite interleaved vertices for each planet layer", () => {
  const { terrain, clouds, lights } = buildPlanet();
  for (const data of [terrain, clouds, lights]) {
    expect(data.length).toBeGreaterThan(0);
    expect(data.length % (data === lights ? 10 : 30)).toBe(0);
    expect(data.every(Number.isFinite)).toBe(true);
  }
});
