import { describe, expect, it } from "vitest";

import { technologies, templates } from "./researchSamples";
import { findTechnologies } from "./technologySearch";

const found = (query: string) =>
  findTechnologies(templates, technologies, query).map((id) => technologies.find((it) => it.id === id)?.name);

describe("findTechnologies", () => {
  it("finds a technology by its name or what its card says", () => {
    expect(found("heavy arm")).toStrictEqual(["Heavy armor"]);
    expect(found("tank")).toStrictEqual(["Armor", "Tank works", "Heavy armor"]);
    expect(found("silo 2")).toStrictEqual(["Fuel depots"]);
  });

  it("finds it by the resources it shows as icons", () => {
    expect(found("metals")).toStrictEqual(["Mechanized mining", "Scrap sorting", "Deep mining", "Closed loop"]);
  });

  it("goes by how words start", () => {
    // no farm
    expect(found("arm")).toStrictEqual(["Standard arms", "Armor", "Heavy armor", "Mass production"]);
  });

  it("makes nothing of capitals, accents and punctuation", () => {
    expect(found("  TÂNK, ")).toStrictEqual(found("tank"));
  });

  it("finds nothing for what is nowhere, nor for no word at all", () => {
    expect(found("tank farm")).toStrictEqual([]);
    expect(found("")).toStrictEqual([]);
    expect(found(" + ")).toStrictEqual([]);
  });
});
