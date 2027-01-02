import { describe, expect, it } from "vitest";

import type { Consequence, LastingMeta, NationMeta, WaitingEvent } from "../session/protocol";
import { canChoose, consequencesOf, eventsOf, lastingOn, leavesToChance } from "./events";
import { stocksOf } from "./stocks";
import { BANDITS, VIEWER, holdingsOf, worldOf } from "./testWorld";

const LANDFALL = 0;
const NORTHGATE = 2;
const TAX = { figure: "taxes", of: null, percent: -25, units: 0 } as const;

const EVENT: WaitingEvent = {
  number: 3,
  icon: "population",
  settlement: LANDFALL,
  unit: null,
  title: "No room left",
  text: "Families sleep in the stairwells.",
  options: [
    { id: "shelters", text: "Put up shelters", cost: { credits: 160 }, closed: null, does: [] },
    { id: "ask", text: "Ask around", cost: {}, closed: "Nobody to ask", does: [] },
    { id: "wait", text: "Wait", cost: {}, closed: null, does: [{ type: "nothing" }] },
  ],
};

const world = (waiting: WaitingEvent[], lasting: LastingMeta[] = []) =>
  worldOf(
    4,
    {
      waiting,
      lasting,
      resources: [{ resource: "credits", quantity: 100, income: 20, depletion: 0, limit: null }],
      settlements: [
        { id: LANDFALL, name: "Landfall", holdings: holdingsOf() },
        { id: NORTHGATE, name: "Northgate", holdings: holdingsOf() },
      ],
    },
    [{ owner: VIEWER, settlement: true }, { owner: VIEWER, unit: true }, { owner: VIEWER, settlement: true }, {}],
  );

const viewed = (waiting: WaitingEvent[]) => {
  const state = world(waiting);
  return eventsOf(state, stocksOf(state.meta, VIEWER));
};

describe("the events that wait", () => {
  it("say what they are about, and where it is", () => {
    const about = { ...EVENT, settlement: null };
    const [town, division, nation, gone] = viewed([EVENT, { ...about, unit: 0 }, about, { ...EVENT, settlement: 9 }]);
    expect([town.about, town.tile]).toStrictEqual(["Landfall", 0]);
    expect([division.about, division.tile]).toStrictEqual(["Infantry division", 1]);
    expect([nation.about, nation.tile]).toStrictEqual([null, null]);
    expect([gone.about, gone.tile]).toStrictEqual(["a settlement", null]);
  });

  it("say which options can be chosen, and what is missing for the others", () => {
    const [{ options }] = viewed([EVENT]);
    expect(options.map(canChoose)).toStrictEqual([false, false, true]);
    expect(options[0].lacking).toStrictEqual([{ resource: "credits", missing: 60, turns: 3, noRoom: false }]);
    expect(options[1].closed).toBe("Nobody to ask");
  });
});

describe("what an event does", () => {
  it("names all but what the event is about, on both sides of a chance", () => {
    const list: Consequence[] = [
      { type: "people", settlement: LANDFALL, change: -5 },
      { type: "lasting", settlement: NORTHGATE, turns: 3, effects: [TAX] },
      { type: "lasting", settlement: null, turns: 3, effects: [TAX] },
      {
        type: "chance",
        percent: 40,
        then: [{ type: "companies", unit: 0, change: -1 }],
        otherwise: [{ type: "replaceMayor", settlement: NORTHGATE }],
      },
      { type: "gain", resource: "metals", amount: 5, lost: 0 },
    ];
    expect(consequencesOf(world([]), EVENT, list)).toStrictEqual([
      { type: "people", settlement: null, change: -5 },
      { type: "lasting", settlement: "Northgate", everywhere: false, turns: 3, effects: [TAX] },
      { type: "lasting", settlement: null, everywhere: true, turns: 3, effects: [TAX] },
      {
        type: "chance",
        percent: 40,
        then: [{ type: "companies", unit: "Infantry division", change: -1 }],
        otherwise: [{ type: "replaceMayor", settlement: "Northgate" }],
      },
      { type: "gain", resource: "metals", amount: 5, lost: 0 },
    ]);
  });

  it("names the raiders who are paid as their nation is", () => {
    const truce = { type: "truce", raiders: "bandits", turns: 30, strength: 55 } as const;
    const among = (others: NationMeta[]) => consequencesOf(worldOf(1, { others }, [{}]), EVENT, [truce]);
    expect(among([{ ...BANDITS, name: "The Rust Riders" }])).toStrictEqual([{ ...truce, raiders: "The Rust Riders" }]);
    expect(among([])).toStrictEqual([truce]);
  });

  it("is known beforehand but for chances and secrets", () => {
    expect(leavesToChance([{ type: "nothing" }, { type: "follow" }])).toBe(false);
    expect(leavesToChance([{ type: "gain" }, { type: "chance" }])).toBe(true);
    expect(leavesToChance([{ type: "unknown" }])).toBe(true);
  });
});

describe("what events left for a while", () => {
  it("counts for a settlement of its own first, then for all of them", () => {
    const left = (title: string, settlement: number | null): LastingMeta => ({
      title,
      settlement,
      turns: 4,
      effects: [TAX],
    });
    const { meta } = world(
      [],
      [left("Everywhere", null), left("Landfall's", LANDFALL), left("Northgate's", NORTHGATE)],
    );
    const titles = (settlement: number) => lastingOn(meta, settlement).map(({ title }) => title);
    expect(titles(LANDFALL)).toStrictEqual(["Landfall's", "Everywhere"]);
    expect(titles(NORTHGATE)).toStrictEqual(["Northgate's", "Everywhere"]);
    expect(lastingOn(null, LANDFALL)).toStrictEqual([]);
  });
});
