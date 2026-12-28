import { describe, expect, it } from "vitest";

import { COMPANY_LAYOUTS, companyRows, companyStates, describeStrength } from "./entities";

describe("a unit's strength", () => {
  it("is drawn active companies first, then the suppressed, then the lost", () => {
    expect(companyStates({ companies: 5, suppressed: 2, lost: 1 })).toStrictEqual([
      "active",
      "active",
      "suppressed",
      "suppressed",
      "lost",
    ]);
    expect(companyStates({ companies: 3, suppressed: 0, lost: 0 })).toStrictEqual(["active", "active", "active"]);
    // broken: every company it has left is suppressed
    expect(companyStates({ companies: 2, suppressed: 1, lost: 1 })).toStrictEqual(["suppressed", "lost"]);
  });

  it("is drawn in one line up to six companies, then in even lines, the longer first", () => {
    const lengths = (companies: number) =>
      companyRows(Array.from({ length: companies }, (_, company) => company)).map((row) => row.length);
    expect(lengths(1)).toStrictEqual([1]);
    expect(lengths(6)).toStrictEqual([6]);
    expect(lengths(7)).toStrictEqual([4, 3]);
    expect(lengths(8)).toStrictEqual([4, 4]);
    expect(companyRows(["a", "b", "c", "d", "e", "f", "g"]).flat()).toStrictEqual(["a", "b", "c", "d", "e", "f", "g"]);
  });

  it.each(["counter", "painted"] as const)("stays on the unit's own hex: %s", (look) => {
    const { width, height, y, left, radius, pitch, lineHeight, perRow, strip } = COMPANY_LAYOUTS[look];
    // half the width of a pointy-top hex this far below its centre, once past its upright sides
    const halfWidthAt = (below: number) => Math.min(width / 2, ((height / 2 - below) / (height / 4)) * (width / 2));

    // the most companies a division has, MAX_UNIT_COMPANIES in the simulation
    for (let companies = 1; companies <= 8; companies++) {
      companyRows(Array.from({ length: companies }), perRow).forEach((line, index) => {
        const span = (line.length - 1) * pitch;
        const start = left === null ? -span / 2 : left - width / 2;
        const reach = strip?.padding ?? radius;
        const below = y + index * lineHeight - height / 2 + (strip ? strip.height / 2 : radius);
        const room = halfWidthAt(below);
        expect(start - reach, `${companies} companies, line ${index + 1}`).toBeGreaterThanOrEqual(-room);
        expect(start + span + reach, `${companies} companies, line ${index + 1}`).toBeLessThanOrEqual(room);
      });
    }
  });

  it("reads as the companies left, and those suppressed if any", () => {
    expect(describeStrength({ companies: 4, suppressed: 1, lost: 1 })).toBe("3 of 4 companies, 1 suppressed");
    expect(describeStrength({ companies: 3, suppressed: 0, lost: 0 })).toBe("3 of 3 companies");
    expect(describeStrength({ companies: 1, suppressed: 0, lost: 0 })).toBe("1 of 1 company");
  });
});
