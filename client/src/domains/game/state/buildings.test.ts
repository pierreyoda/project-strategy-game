import { describe, expect, it } from "vitest";

import { BuildingState } from "../session/protocol";
import { isDisabled } from "./buildings";

const { Halted, SwitchedOff, UnderConstruction, Unpowered, Upgrading } = BuildingState;

describe("a building that stands without working", () => {
  it("is one switched off, unpaid, without power or cut off", () => {
    for (const state of [Halted, SwitchedOff, Unpowered, Upgrading | Halted]) {
      expect(isDisabled({ state, cutOff: false })).toBe(true);
    }
    expect(isDisabled({ state: 0, cutOff: true })).toBe(true);
  });

  it("is not one at work, nor one still going up", () => {
    for (const state of [0, Upgrading, UnderConstruction]) {
      expect(isDisabled({ state, cutOff: false })).toBe(false);
    }
    expect(isDisabled({ state: UnderConstruction, cutOff: true })).toBe(false);
  });
});
