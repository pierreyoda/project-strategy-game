import { describe, expect, it } from "vitest";

import { BuildingState } from "../../session/protocol";
import { buildingStatus } from "./buildingStatus";
import { choiceKey, choicesOf } from "./choices";

const { Upgrading, Halted, SwitchedOff } = BuildingState;

describe("how a building fares", () => {
  const status = (state: number, short = false) => {
    const { badge, note, off, upgrading, idle } = buildingStatus({ state }, short);
    return { badge: badge?.text, alarming: note?.alarming, off, upgrading, idle };
  };

  it("says nothing of one that works", () => {
    expect(status(0)).toStrictEqual({
      badge: undefined,
      alarming: undefined,
      off: false,
      upgrading: false,
      idle: false,
    });
  });

  it("names what stops it, and only alarms when nobody chose it", () => {
    expect(status(Halted)).toMatchObject({ badge: "Halted", alarming: true, idle: true });
    expect(status(0, true)).toMatchObject({ badge: "No power", alarming: true, idle: true });
    expect(status(SwitchedOff)).toMatchObject({ badge: "Off", off: true, idle: true });
    expect(status(SwitchedOff).alarming).not.toBe(true);
    expect(status(Upgrading)).toMatchObject({ badge: "Upgrading", upgrading: true, idle: false });
  });
});

describe("what a tile is offered", () => {
  const option = (template: string, favoured?: string) => ({ template, type: template, sprite: null, favoured });

  it("puts what suits it best first, and the district last", () => {
    const choices = choicesOf({
      options: [option("workshop"), option("mine", "Deposit"), option("solar_plant")],
      district: { settlement: 0, cost: { credits: 100 }, turns: 2, housing: 500 },
    });
    expect(choices.map(choiceKey)).toStrictEqual(["mine", "workshop", "solar_plant", "district"]);
  });

  it("is nothing without either", () => {
    expect(choicesOf({})).toStrictEqual([]);
  });
});
