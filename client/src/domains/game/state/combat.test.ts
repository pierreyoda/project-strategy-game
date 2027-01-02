import { describe, expect, it } from "vitest";

import { type AttackForecast, type Fight, type FightSide, type UnitOrders, UnitState } from "../session/protocol";
import { attackViewOf, canStillAct, combatFor, fightNoteOf, mapTargetsOf, replacementOf, targetOn } from "./combat";
import { BANDITS, COMBAT, RIVAL, TIERS, type TestTile, VIEWER, worldOf } from "./testWorld";

const FORECAST: AttackForecast = {
  odds: 2,
  factors: [{ factor: "strength", shift: 2 }],
  attack: 16,
  defence: 8,
  attackerLoses: [{ companies: 1, percent: 100 }],
  defenderLoses: [{ companies: 1, percent: 100 }],
  destroyed: 0,
  fallsBack: 30,
  overruns: 0,
  worn: 0,
  cornered: false,
};

/** The viewer's unit 0 with the rival's 1 and 2 on either side, on a row that wraps around, and its 3 further on. */
const COLUMNS = 6;
const ROW: TestTile[] = [
  { owner: VIEWER, unit: true, movementLeft: 0 },
  { owner: RIVAL, unit: true },
  {},
  { owner: RIVAL, unit: true },
  {},
  { owner: RIVAL, unit: true },
];
const world = (own: TestTile = {}, tiles = ROW) => worldOf(COLUMNS, {}, [{ ...tiles[0], ...own }, ...tiles.slice(1)]);
const ORDERS: UnitOrders = {
  targets: [
    { unit: 1, forecast: FORECAST, refusal: null },
    { unit: 3, forecast: null, refusal: "the unit has attacked already this turn" },
  ],
  prizes: [],
  replacement: { type: "noneLost" },
  returned: {},
};

describe("what a unit learned", () => {
  it("shows in its figures, whoever's it is", () => {
    const { units } = world({ experience: 160 }, [ROW[0], { ...ROW[1], experience: 80 }, ...ROW.slice(2)]);
    expect(units.get(0)).toMatchObject({ tier: { id: "elite" }, experience: 160, movement: 3, sight: 2 });
    expect(units.get(1)).toMatchObject({ tier: { id: "veteran" }, experience: 0, movement: 2 });
    expect(units.get(2)?.tier?.id).toBe("green");
  });

  it("has it do without supply for longer", () => {
    const tier = (id: string) => ({ tier: TIERS.find((tier) => tier.id === id)! });
    expect(combatFor(COMBAT, tier("veteran"))).toStrictEqual({ ...COMBAT, noAttack: 3, suppressed: 4 });
    expect(combatFor(COMBAT, tier("green"))).toStrictEqual(COMBAT);
    expect(combatFor(COMBAT, { tier: null })).toStrictEqual(COMBAT);
    expect(combatFor(null, tier("elite"))).toBeNull();
  });
});

describe("the enemies a unit has within reach", () => {
  it("are found by their tile, and marked when they can be attacked", () => {
    const state = world();
    expect([1, 3, 5].map((tile) => targetOn(state, ORDERS, tile))).toStrictEqual([1, null, 3]);
    expect(targetOn(state, null, 1)).toBeNull();
    expect(mapTargetsOf(state, ORDERS)).toStrictEqual([{ tile: 1, odds: 2 }]);
  });

  it("come with what attacking them would come to, or why they cannot be", () => {
    const state = world();
    const own = state.units.get(0)!;
    expect(attackViewOf(state, ORDERS, own, 1)).toMatchObject({ target: { tile: 1 }, forecast: FORECAST });
    expect(attackViewOf(state, ORDERS, own, 3)).toMatchObject({ target: { tile: 5 }, forecast: null });
    expect(attackViewOf(state, ORDERS, own, 2), "out of reach").toBeNull();
    expect(attackViewOf(state, ORDERS, own, null)).toBeNull();
  });

  it("are told apart when we paid them to leave us alone", () => {
    const row = [...ROW.slice(0, 1), { owner: BANDITS.id, unit: true }, ...ROW.slice(2)];
    const truceIn = (truces: Record<number, number>) => {
      const state = worldOf(COLUMNS, { others: [BANDITS], truces }, row);
      return attackViewOf(state, ORDERS, state.units.get(0)!, 1)?.truce;
    };
    expect(truceIn({ [BANDITS.id]: 3 })).toBe("Bandits");
    expect(truceIn({ 3: 3 }), "others").toBeNull();
  });
});

describe("whether a unit still has something to do", () => {
  const acts = (own: TestTile, tiles = ROW) => {
    const state = world(own, tiles);
    return canStillAct(state, state.units.get(0)!);
  };

  it("goes by where it can go, then by whom it can attack", () => {
    expect(acts({})).toBe(true);
    expect(acts({ movementLeft: 1 }, [ROW[0], {}, {}, {}, {}, {}]), "somewhere to go").toBe(true);
    expect(acts({ unitState: UnitState.HasAttacked })).toBe(false);
    expect(acts({ turnsUnsupplied: 1 })).toBe(true);
    expect(acts({ turnsUnsupplied: 2 }), "out of supply for too long").toBe(false);
    expect(acts({ turnsUnsupplied: 2, experience: 80 }), "veterans do without for a turn longer").toBe(true);
    expect(acts({ turnsUnsupplied: 3, experience: 80 })).toBe(false);
    expect(acts({}, [ROW[0], {}, ROW[3], {}, {}, {}]), "nobody next to it").toBe(false);
  });
});

describe("replacing a company", () => {
  const { meta } = worldOf(
    1,
    { resources: [{ resource: "credits", quantity: 9, income: 3, depletion: 0, limit: null }] },
    [{}],
  );

  it("tells what it takes and what is lacking, or why it cannot be", () => {
    expect(
      replacementOf(meta, { type: "offered", cost: { credits: 15 }, people: 125, settlement: 0, experience: 28 }),
    ).toStrictEqual({
      refusal: null,
      cost: { credits: 15 },
      people: 125,
      experience: 28,
      lacking: [{ resource: "credits", missing: 6, turns: 2, noRoom: false }],
    });
    expect(replacementOf(meta, { type: "refused", reason: "the unit is out of supply" })).toStrictEqual({
      refusal: "the unit is out of supply",
    });
    expect(replacementOf(meta, { type: "noneLost" })).toBeNull();
    expect(replacementOf(meta, undefined)).toBeNull();
  });
});

describe("what the map says of a fight", () => {
  const side = (overrides: Partial<FightSide>): FightSide => ({
    unit: 0,
    nation: VIEWER,
    tile: 4,
    lost: 0,
    suppressed: 0,
    destroyed: false,
    ...overrides,
  });
  const note = (attacker: Partial<FightSide>, defender: Partial<FightSide>, rest: Partial<Fight> = {}) => {
    const fight = { odds: 0, fellBack: null, cornered: false, again: false, ...rest };
    const { words, trail } = fightNoteOf({
      ...fight,
      attacker: side(attacker),
      defender: side({ nation: RIVAL, tile: 5, ...defender }),
    });
    return { words: words.map(({ tile, lines }) => [tile, ...lines.map(({ text }) => text)]), trail };
  };

  it("is what it cost each side, on its tile", () => {
    expect(note({ lost: 1 }, { lost: 2, suppressed: 3 })).toStrictEqual({
      words: [
        [4, "−1"],
        [5, "−2", "3 suppressed"],
      ],
      trail: null,
    });
    expect(note({ suppressed: 1 }, { lost: 4, destroyed: true }).words).toStrictEqual([
      [4, "1 suppressed"],
      [5, "Destroyed"],
    ]);
    expect(note({ lost: 3 }, {}).words).toStrictEqual([
      [4, "−3"],
      [5, "Holds"],
    ]);
  });

  it("follows a defender that falls back, and says when it could not", () => {
    expect(note({ lost: 1 }, { lost: 1 }, { fellBack: 6 })).toStrictEqual({
      words: [
        [4, "−1"],
        [6, "−1"],
        [5, "Falls back"],
      ],
      trail: { from: 5, to: 6 },
    });
    expect(note({ lost: 1 }, {}, { fellBack: 6 }).words, "for nothing lost").toStrictEqual([
      [4, "−1"],
      [5, "Falls back"],
    ]);
    expect(note({ lost: 1 }, { suppressed: 4 }, { cornered: true }).words[1]).toStrictEqual([
      5,
      "Cornered",
      "4 suppressed",
    ]);
  });
});
