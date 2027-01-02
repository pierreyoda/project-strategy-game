import { describe, expect, it } from "vitest";

import type { Fight, FightSide, GameEvent } from "../session/protocol";
import { journalRows, logLineOf } from "./turnLog";

const VIEWER = 0;
const RIVAL = 1;

const NATIONS = [
  { id: VIEWER, name: "Aurelia" },
  { id: RIVAL, name: "The Tidal League" },
];

const lineOf = (event: GameEvent) => logLineOf({ kind: "event", event }, VIEWER, NATIONS);

describe("the turn log", () => {
  it("tells what the simulation says of the viewer's orders and of the world, and never of a rival's", () => {
    const message = "Bought 70 metals for 385 credits.";
    expect(lineOf({ type: "log", nation: VIEWER, message })).toBe(message);
    expect(lineOf({ type: "log", nation: null, message })).toBe(message);
    expect(lineOf({ type: "log", nation: RIVAL, message })).toBeNull();
  });

  it("calls a nation by its name, and by its number while nothing says what it is", () => {
    const shortage = { type: "resourceShortage", nation: RIVAL, resource: "food" } as const;
    expect(lineOf(shortage)).toBe("The Tidal League has run out of food.");
    expect(logLineOf({ kind: "event", event: shortage }, VIEWER, [])).toBe("Nation 2 has run out of food.");
    expect(lineOf({ type: "commandRejected", nation: VIEWER, reason: "the tile is occupied" })).toBe(
      "Aurelia was refused an order: the tile is occupied",
    );
  });

  it("keeps how a rival's buildings fare to itself", () => {
    const completed = { type: "buildingCompleted", building: 3, level: 1 } as const;
    expect(lineOf({ ...completed, nation: VIEWER })).toBe("A building was completed.");
    expect(lineOf({ ...completed, nation: RIVAL })).toBeNull();
  });

  it("tells of what the viewer's divisions learned, by the name of their tier", () => {
    const names = { technologies: [], tiers: [{ id: "veteran", name: "Veteran" }] };
    const event = { type: "tierReached", nation: VIEWER, unit: 3, tile: 7, tier: "veteran", rose: true } as const;
    const told = (of: GameEvent) => logLineOf({ kind: "event", event: of }, VIEWER, NATIONS, names);
    expect(told(event)).toBe("A division is now veteran.");
    expect(told({ ...event, rose: false })).toBe("With recruits in its ranks, a division is back to veteran.");
    expect(told({ ...event, nation: RIVAL })).toBeNull();
  });

  it("calls what was discovered by its name", () => {
    const event = { type: "technologyDiscovered", nation: VIEWER, technology: "deep_drilling" } as const;
    const technologies = [{ id: "deep_drilling", name: "Deep drilling" }];
    expect(logLineOf({ kind: "event", event }, VIEWER, NATIONS, { technologies, tiers: [] })).toBe(
      "Deep drilling was discovered.",
    );
    expect(lineOf({ ...event, nation: RIVAL })).toBeNull();
  });

  it("tells of the viewer's events, and of what was made of them", () => {
    const raised = { type: "incidentRaised", nation: VIEWER, number: 3, title: "No room left" } as const;
    expect(lineOf(raised)).toBe("No room left: an event waits for an answer.");
    expect(lineOf({ ...raised, nation: RIVAL })).toBeNull();
    const answered = { ...raised, type: "incidentAnswered", option: "They will manage", came: [] } as const;
    expect(lineOf({ ...answered, came: [] })).toBe("No room left: “They will manage”");
    expect(lineOf({ ...answered, came: [], nation: RIVAL })).toBeNull();
  });

  it("tells of what is taken to those it is about, and of nations falling to everyone", () => {
    const taken = { type: "settlementTaken", settlement: 1, tile: 4, left: 300 } as const;
    // the simulation's own line names the settlement
    expect(lineOf({ ...taken, nation: VIEWER, from: RIVAL })).toBeNull();
    expect(lineOf({ ...taken, nation: RIVAL, from: VIEWER })).toBeNull();
    expect(lineOf({ ...taken, nation: RIVAL, from: 2 })).toBe("The Tidal League took a settlement from Nation 3.");
    const outpost = { type: "outpostTaken", building: 1, tile: 4 } as const;
    expect(lineOf({ ...outpost, nation: VIEWER, from: RIVAL })).toBe("An outpost of The Tidal League was taken.");
    expect(lineOf({ ...outpost, nation: RIVAL, from: VIEWER })).toBe("An outpost was lost to The Tidal League.");
    expect(lineOf({ ...outpost, nation: RIVAL, from: 2 })).toBeNull();
    expect(lineOf({ type: "nationFell", nation: RIVAL, by: VIEWER })).toBe(
      "The Tidal League has fallen: it lost its last settlement.",
    );
    expect(lineOf({ type: "gameWon", nation: VIEWER })).toBe("Aurelia has won: no other nation is left.");
  });

  it("tells of what raiders do to those they do it to", () => {
    const bandits = { from: 2, nation: VIEWER } as const;
    const nations = [...NATIONS, { id: 2, name: "Bandits" }];
    const told = (event: GameEvent) => {
      const line = (of: GameEvent) => logLineOf({ kind: "event", event: of }, VIEWER, nations);
      expect(line({ ...event, nation: RIVAL } as GameEvent), event.type).toBeNull();
      return line(event);
    };
    const founded = { type: "lairFounded", building: 1, ...bandits } as const;
    expect(told({ ...founded, side: "north-east" })).toBe("Bandits settled close by, to the north-east.");
    expect(told({ ...founded, side: null })).toBe("Bandits settled close by.");
    expect(told({ type: "raidGathering", target: 4, side: "east", turns: 3, ...bandits })).toBe(
      "Bandits gather to the east: a raid sets out in 3 turns.",
    );
    expect(told({ type: "raidOver", beaten: true, ...bandits })).toBe("The raid is over: Bandits were beaten.");
    expect(told({ type: "raidOver", beaten: false, ...bandits })).toBe("The raid is over: Bandits went home.");
    const sacked = { settlement: 1, tile: 4, stolen: {}, left: 30, razed: [] };
    expect(told({ type: "settlementSacked", ...sacked, ...bandits })).toBe("Bandits sacked one of our settlements.");
    const outpost = { building: 1, tile: 4, ...bandits };
    expect(told({ type: "outpostRazed", ...outpost })).toBe("Bandits razed one of our outposts.");
    expect(told({ type: "lairCleared", level: 1, came: [], ...outpost })).toBe("We destroyed a lair of Bandits.");
  });

  describe("of a fight", () => {
    const side = (nation: number, overrides: Partial<FightSide>): FightSide => ({
      unit: 0,
      nation,
      tile: 0,
      lost: 0,
      suppressed: 0,
      destroyed: false,
      ...overrides,
    });
    const fight = (
      [attacker, first]: [number, Partial<FightSide>],
      [defender, second]: [number, Partial<FightSide>],
      rest: Partial<Fight> = {},
    ) =>
      lineOf({
        type: "unitAttacked",
        odds: 0,
        fellBack: null,
        cornered: false,
        again: false,
        attacker: side(attacker, first),
        defender: side(defender, second),
        ...rest,
      });

    it("tells what the viewer's attack came to", () => {
      expect(fight([VIEWER, { lost: 1 }], [RIVAL, { lost: 2 }], { fellBack: 4 })).toBe(
        "Our attack: they lost 2 companies and fell back. We lost 1 company.",
      );
      expect(fight([VIEWER, { suppressed: 1 }], [RIVAL, { suppressed: 3 }])).toBe(
        "Our attack: they had 3 companies suppressed and held. We had 1 company suppressed.",
      );
      expect(fight([VIEWER, { suppressed: 1 }], [RIVAL, { lost: 1, suppressed: 4 }], { cornered: true })).toBe(
        "Our attack: they lost 1 company, had 4 suppressed and could not fall back. We had 1 company suppressed.",
      );
      expect(fight([VIEWER, { lost: 1 }], [RIVAL, { lost: 3, destroyed: true }])).toBe(
        "Our attack: they lost the division. We lost 1 company.",
      );
    });

    it("tells what a rival's cost, a division that is no more having a line of its own", () => {
      expect(fight([RIVAL, { lost: 2 }], [VIEWER, {}])).toBe(
        "One of our divisions was attacked: we held. They lost 2 companies.",
      );
      expect(fight([RIVAL, { lost: 2 }], [VIEWER, { lost: 4, destroyed: true }])).toBe(
        "One of our divisions was attacked. They lost 2 companies.",
      );
      expect(lineOf({ type: "unitDestroyed", unit: 0, nation: VIEWER, tile: 0 })).toBe(
        "One of our units was destroyed.",
      );
    });

    it("is not told to anyone else", () => {
      expect(fight([RIVAL, { lost: 2 }], [RIVAL + 1, {}])).toBeNull();
    });
  });

  it("says why an order was refused", () => {
    const rejection = { kind: "tradeRefused", message: "no trade: there is room for 10 more oil" } as const;
    expect(logLineOf({ kind: "rejected", rejection }, VIEWER, NATIONS)).toBe(rejection.message);
  });
});

it("keeps the last eight visible journal entries, including repeated events", () => {
  const turn = (n: number) => ({ kind: "event", event: { type: "turnStarted", turn: n } }) as const;
  const rows = journalRows(
    [
      ...Array.from({ length: 9 }, (_, i) => turn(i)),
      turn(8),
      { kind: "event", event: { type: "log", nation: RIVAL, message: "Private" } },
    ],
    VIEWER,
    NATIONS,
  );
  expect(rows).toHaveLength(8);
  expect(rows[0]).toEqual({ icon: "turn", text: "— Turn 2 —" });
  expect(rows[6]).toEqual(rows[7]);
});

it("calls discoveries by their name in the journal, with icons for research, events and raiders", () => {
  const of = (event: GameEvent) =>
    journalRows([{ kind: "event", event }], VIEWER, NATIONS, {
      technologies: [{ id: "deep_drilling", name: "Deep drilling" }],
      tiers: [],
    });
  expect(of({ type: "technologyDiscovered", nation: VIEWER, technology: "deep_drilling" })).toEqual([
    { icon: "research", text: "Deep drilling was discovered." },
  ]);
  expect(of({ type: "incidentRaised", nation: VIEWER, number: 1, title: "No room left" })[0].icon).toBe(
    "notifications",
  );
  expect(of({ type: "raidGathering", nation: VIEWER, from: 2, target: 4, side: "east", turns: 3 })[0].icon).toBe(
    "raid",
  );
  expect(of({ type: "lairFounded", nation: VIEWER, from: 2, building: 1, side: null })[0].icon).toBe("lair");
});
