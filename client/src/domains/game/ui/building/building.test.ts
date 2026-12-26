import { describe, expect, it } from "vitest";

import { BuildingState } from "../../session/protocol";
import { buildingStatus } from "./buildingStatus";
import { unitSupplyText } from "../unitSupplyText";
import { choiceKey, choicesOf } from "./choices";
import { outpostText } from "./outpostText";

const { Upgrading, Halted, SwitchedOff } = BuildingState;

describe("how a building fares", () => {
  const status = (state: number, short = false) => {
    const { badge, note, off, upgrading, idle } = buildingStatus({ state, outpost: false, cutOff: false }, short);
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

describe("a building cut off", () => {
  const cut = (state: number, outpost: boolean) => buildingStatus({ state, outpost, cutOff: true }, false);

  it("does and draws nothing, and says what it waits for", () => {
    expect(cut(0, true)).toMatchObject({ badge: { text: "Cut off" }, idle: true, drawing: false });
    expect(cut(0, true).note?.text).toContain("until supply reaches it again");
    expect(cut(0, false).note?.text, "a mine on land an outpost opened").toContain("The outpost that opened this land");
    expect(cut(Upgrading, true).note?.text).toContain("Its works wait.");
  });

  it("is off first when its owner switched it off", () => {
    expect(cut(SwitchedOff, true)).toMatchObject({ badge: { text: "Off" }, off: true });
  });
});

describe("what an outpost does", () => {
  const plain = { supply: null, sight: 2, opensLand: false, stopsRivals: false };

  it("is told in a line, its sight when that is what it is for", () => {
    expect(outpostText({ ...plain, opensLand: true })).toBe("Opens the land next to it to mines and pumps");
    expect(outpostText({ ...plain, supply: 5 })).toBe("Carries supply 5 points further");
    expect(outpostText({ ...plain, stopsRivals: true, sight: 3 })).toBe("Stops rivals next to it, sees 3 tiles around");
    expect(outpostText({ ...plain, sight: 5 })).toBe("Sees 5 tiles around");
    expect(outpostText(plain)).toBe("Sees 2 tiles around");
  });
});

describe("a unit's supply", () => {
  const read = (turns: number, supplied: boolean) => unitSupplyText({ turns, supplied });

  it("says nothing of a unit in supply", () => {
    expect(read(0, true)).toStrictEqual({ label: "In supply", alarming: false, cost: null });
  });

  it("warns of what is lost, before it is and as it grows", () => {
    expect(read(0, false)).toMatchObject({ label: "Beyond supply", alarming: true });
    expect(read(1, false).label).toBe("Out for 1 turn");
    expect(read(1, false).cost).toContain("One more turn, and it moves half as far.");
    expect(read(4, false).label).toBe("Out for 4 turns");
    expect(read(4, false).cost).toBe("It recovers no suppressed company, and moves half as far.");
  });

  it("tells when a unit that is back gets over it", () => {
    expect(read(1, true)).toMatchObject({ label: "Back in supply", alarming: false });
    expect(read(1, true).cost).not.toContain("moves");
    expect(read(2, true).cost).toContain("moves as far as it can");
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

  it("puts the outposts after what a settlement makes of it", () => {
    const choices = choicesOf({
      district: { settlement: 0, cost: { credits: 100 }, turns: 2, housing: 500 },
      outposts: [option("fort"), option("node")],
    });
    expect(choices.map(choiceKey)).toStrictEqual(["district", "fort", "node"]);
  });

  it("is nothing without either", () => {
    expect(choicesOf({})).toStrictEqual([]);
  });
});
