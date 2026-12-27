import { describe, expect, it } from "vitest";

import { BuildingState, type CombatMeta } from "../../session/protocol";
import { COMBAT } from "../../state/testWorld";
import { buildingStatus } from "./buildingStatus";
import { unitSupplyText } from "../unitSupplyText";
import { choiceKey, choicesOf } from "./choices";
import { doesText, outpostText, storesText } from "./outpostText";

const { Upgrading, Halted, SwitchedOff } = BuildingState;

describe("how a building fares", () => {
  const status = (state: number, short = false) => {
    const { badge, note, off, upgrading, idle } = buildingStatus(
      { state, outpost: false, beside: null, cutOff: false },
      { short },
    );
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
  const cut = (state: number, outpost: boolean, beside: string | null = null) =>
    buildingStatus({ state, outpost, beside, cutOff: true }, {});

  it("does and draws nothing, and says what it waits for", () => {
    expect(cut(0, true)).toMatchObject({ badge: { text: "Cut off" }, idle: true, drawing: false });
    expect(cut(0, true).note?.text).toContain("until supply reaches it again");
    expect(cut(0, false).note?.text, "a mine on land an outpost opened").toContain("The outpost that opened this land");
    expect(cut(0, false, "Logistics node").note?.text, "a silo beside one").toContain(
      "The logistics node it goes with stopped",
    );
    expect(cut(Upgrading, true).note?.text).toContain("Its works wait.");
  });

  it("is off first when its owner switched it off", () => {
    expect(cut(SwitchedOff, true)).toMatchObject({ badge: { text: "Off" }, off: true });
  });
});

describe("a building with no room for what it makes", () => {
  const full = (state: number, upkeep = {}) =>
    buildingStatus({ state, outpost: false, beside: "Fort", cutOff: false }, { full: ["vehicles"], upkeep });

  it("stays open, and leaves alone what it makes it of", () => {
    const status = full(0, { credits: 5, metals: 5 });
    expect(status).toMatchObject({ badge: { text: "Full" }, full: true, idle: false, drawing: true });
    expect(status.note).toStrictEqual({
      text: "No room for more vehicles: it makes none, and leaves its metals alone, until there is.",
      alarming: false,
    });
    expect(full(0, { credits: 2 }).note?.text).toBe("No room for more vehicles: it makes none until there is.");
  });

  it("is told after what stops it altogether", () => {
    expect(full(SwitchedOff)).toMatchObject({ badge: { text: "Off" }, full: false, idle: true });
    expect(full(Upgrading)).toMatchObject({ badge: { text: "Upgrading" }, note: null, full: true });
  });
});

describe("a building that stores something", () => {
  const note = (state: number, cutOff = false) =>
    buildingStatus({ state, outpost: false, beside: "Logistics node", cutOff }, { stores: { oil: 150 } }).note?.text;

  it("says that it keeps it whatever stops it", () => {
    const kept = "What it holds is kept, and nothing more comes in.";
    expect(note(SwitchedOff)).toContain(kept);
    expect(note(Halted)).toContain(kept);
    expect(note(0, true)).toContain(kept);
    expect(note(0)).toBeUndefined();
  });

  it("tells how much, as an outpost tells what it does", () => {
    expect(storesText({ oil: 1500 })).toBe("Room for 1,500 more oil");
    expect(storesText({ oil: 150, metals: 50 })).toBe("Room for 50 more metals and 150 more oil");
    expect(doesText({ stores: { oil: 150 } })).toBe("Room for 150 more oil");
    expect(doesText({ outpost: { supply: 5, sight: 2, opensLand: false, stopsRivals: false, shelters: 0 } })).toBe(
      "Carries supply 5 points further",
    );
    expect(doesText({})).toBeNull();
  });
});

describe("what an outpost does", () => {
  const plain = { supply: null, sight: 2, opensLand: false, stopsRivals: false, shelters: 0 };

  it("is told in a line, its sight when that is what it is for", () => {
    expect(outpostText({ ...plain, opensLand: true })).toBe("Opens the land next to it to mines and pumps");
    expect(outpostText({ ...plain, supply: 5 })).toBe("Carries supply 5 points further");
    expect(outpostText({ ...plain, stopsRivals: true, sight: 3 })).toBe("Stops rivals next to it, sees 3 tiles around");
    expect(outpostText({ ...plain, stopsRivals: true, sight: 3, shelters: 2 })).toBe(
      "Stops rivals next to it, takes 2 off the odds of attacks on it, sees 3 tiles around",
    );
    expect(outpostText({ ...plain, sight: 5 })).toBe("Sees 5 tiles around");
    expect(outpostText(plain)).toBe("Sees 2 tiles around");
  });
});

describe("a unit's supply", () => {
  const read = (
    turns: number,
    supplied: boolean,
    pay = { unpaid: false, short: false },
    combat: CombatMeta | null = null,
  ) => {
    const { label, alarming, cost } = unitSupplyText({ turns, supplied }, pay, combat);
    return { label, alarming, cost: cost?.text ?? null };
  };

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

  it("goes on to what it costs where units fight", () => {
    const paid = { unpaid: false, short: false };
    const costs = [1, 2, 3, 4].map((turns) => read(turns, false, paid, COMBAT).cost);
    expect(costs).toStrictEqual([
      "It recovers no suppressed company. One more turn, and it moves half as far and cannot attack.",
      "It recovers no suppressed company, moves half as far, and cannot attack. One more turn, and it has every company suppressed.",
      "It recovers no suppressed company, moves half as far, cannot attack, and has every company suppressed. One more turn, and it loses 2 companies a turn next to an enemy.",
      "It recovers no suppressed company, moves half as far, cannot attack, has every company suppressed, and loses 2 companies a turn next to an enemy.",
    ]);
    expect(read(2, true, paid, COMBAT).cost).toBe(
      "Once the turn ends, it recovers suppressed companies again, moves as far as it can, and can attack.",
    );
  });

  it("tells when a unit that is back gets over it", () => {
    expect(read(1, true)).toMatchObject({ label: "Back in supply", alarming: false });
    expect(read(1, true).cost).not.toContain("moves");
    expect(read(2, true).cost).toContain("moves as far as it can");
  });

  it("is as good as gone for one that goes unpaid, wherever it stands", () => {
    const short = { unpaid: true, short: true };
    expect(read(0, true, { unpaid: false, short: true })).toMatchObject({ label: "In supply", alarming: false });
    expect(read(0, true, { unpaid: false, short: true }).cost).toContain("Nothing is left to pay it with.");
    expect(read(1, true, short).cost).toBe(
      "Unpaid, it gets by as if out of supply: it recovers no suppressed company. One more turn, and it moves half as far.",
    );
    expect(read(3, true, short).cost).toContain("and moves half as far.");
    expect(unitSupplyText({ turns: 1, supplied: true }, short, null).cost?.alarming).toBe(true);
    // its tile is not the trouble, and never was
    expect(read(2, true, { unpaid: true, short: false })).toMatchObject({ label: "In supply", alarming: false });
    expect(read(2, false, short).label).toBe("Out for 2 turns");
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

  it("keeps the reason of what cannot be ordered there after all", () => {
    const refusal = "the outpost next to the tile is still being built";
    const choices = choicesOf({ outposts: [{ ...option("oil_silo"), refusal }, option("fort")] });
    expect(choices.map((choice) => choice.refusal)).toStrictEqual([refusal, undefined]);
  });

  it("is nothing without either", () => {
    expect(choicesOf({})).toStrictEqual([]);
  });
});
