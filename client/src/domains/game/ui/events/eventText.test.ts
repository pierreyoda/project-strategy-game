import { describe, expect, it } from "vitest";

import { icons } from "../../../../shared/ui/icons";
import { DEFAULT_SCRIPTS } from "../../scripts";
import type { EffectMeta } from "../../session/protocol";
import type { ConsequenceView } from "../../state/events";
import { type EventLine, answerText, costText, eventLines, lastingLines, refusalText } from "./eventText";

const TAXES: EffectMeta = { figure: "taxes", of: null, percent: -20, units: 0 };
const GRID: EffectMeta = { figure: "electricity", of: null, percent: 0, units: -1 };

const read = (line: EventLine): string =>
  "sides" in line
    ? line.sides.map(({ percent, lines }) => `${percent}%: ${lines.map(read).join(" & ")}`).join(" | ")
    : [`${line.tone}:`, line.figure, line.what, line.time].filter((part) => part !== null).join(" ");
const said = (...does: ConsequenceView[]) => eventLines(does).map(read);

describe("what an event does, in words", () => {
  it("says what is gained and lost, and what there is no room for", () => {
    expect(
      said(
        { type: "gain", resource: "metals", amount: 1200, lost: 0 },
        { type: "gain", resource: "oil", amount: 0, lost: 40 },
        { type: "lose", resource: "credits", amount: 30 },
        { type: "research", points: 10, lost: 0 },
        { type: "research", points: 5, lost: 15 },
      ),
    ).toStrictEqual([
      "good: +1,200 metals",
      "neutral: 0 oil, no room for 40 more",
      "bad: −30 credits",
      "good: +10 research",
      "good: +5 research, nothing to put 15 more into",
    ]);
  });

  it("names a place or a division only when it is not what the event is about", () => {
    expect(
      said(
        { type: "people", change: -600, settlement: null },
        { type: "people", change: 120, settlement: "Northgate" },
        { type: "unit", name: "Infantry division", settlement: null },
        { type: "companies", change: -1, unit: null },
        { type: "companies", change: 2, unit: "Scout division" },
        { type: "replaceMayor", settlement: "Northgate" },
      ),
    ).toStrictEqual([
      "bad: −600 people",
      "good: +120 people in Northgate",
      "good: +1 infantry division",
      "bad: −1 company",
      "good: +2 companies of the scout division",
      "neutral: New mayor in Northgate",
    ]);
  });

  it("says for how long raiders are bought off, and what becomes of the money", () => {
    expect(
      said(
        { type: "truce", raiders: "Bandits", turns: 30, strength: 55 },
        { type: "truce", raiders: "Bandits", turns: 1, strength: 0 },
      ),
    ).toStrictEqual([
      "good: Truce with the bandits for 30 turns",
      "bad: +55 strength to their lair",
      "good: Truce with the bandits for 1 turn",
    ]);
  });

  it("says for how long figures move, and how far", () => {
    const lasting = { type: "lasting", turns: 8, settlement: null, everywhere: false, effects: [TAXES] } as const;
    expect(
      said(
        lasting,
        { ...lasting, turns: 1, settlement: "Northgate" },
        { ...lasting, everywhere: true, effects: [TAXES, GRID] },
      ),
    ).toStrictEqual([
      "bad: −20% taxes for 8 turns",
      "bad: −20% taxes in Northgate for 1 turn",
      "bad: −20% taxes in every settlement for 8 turns",
      "good: −1 electricity used by each settlement for 8 turns",
    ]);
  });

  it("shows both sides of a chance, one within the other, and nothing of a side that cannot be", () => {
    const people = { type: "people", change: -600, settlement: null } as const;
    expect(said({ type: "chance", percent: 40, then: [people], otherwise: [{ type: "nothing" }] })).toStrictEqual([
      "40%: bad: −600 people | 60%: neutral: – nothing changes",
    ]);
    const within = { type: "chance", percent: 50, then: [people], otherwise: [] } as const;
    expect(said({ type: "chance", percent: 100, then: [within], otherwise: [] })).toStrictEqual([
      "100%: 50%: bad: −600 people | 50%: neutral: – nothing changes",
    ]);
  });

  it("says that there is something nobody knows, that more comes, and that nothing does", () => {
    expect(said({ type: "unknown" }, { type: "follow", turns: 6 })).toStrictEqual([
      "neutral: ? nobody can tell",
      "neutral: … to be continued in 6 turns",
    ]);
    expect(said()).toStrictEqual(["neutral: – nothing changes"]);
  });

  it("says what is left of what events changed for a while", () => {
    expect(
      lastingLines([
        { title: "Flickering", settlement: null, turns: 5, effects: [TAXES, GRID] },
        { title: "No room left", settlement: 0, turns: 12, effects: [{ ...TAXES, figure: "housing", percent: 20 }] },
      ]),
    ).toStrictEqual([
      { title: "Flickering", turns: 5, figure: "−20%", what: "taxes in every settlement", tone: "bad" },
      { title: "Flickering", turns: 5, figure: "−1", what: "electricity used by each settlement", tone: "good" },
      { title: "No room left", turns: 12, figure: "+20%", what: "housing", tone: "good" },
    ]);
  });
});

describe("what an option asks", () => {
  const credits = { resource: "credits", missing: 45, turns: 3, noRoom: false } as const;

  it("is its price, if any", () => {
    expect(costText({ credits: 160, metals: 40 })).toBe("160 credits, 40 metals");
    expect(costText({})).toBeNull();
  });

  it("is refused for what is missing, with when it will be there, or for what its script says", () => {
    expect(refusalText({ closed: null, lacking: [] })).toBeNull();
    expect(refusalText({ closed: null, lacking: [credits] })).toBe("45 more credits: in 3 turns");
    const metals = { resource: "metals", missing: 5, turns: null, noRoom: false } as const;
    expect(refusalText({ closed: null, lacking: [credits, metals] })).toBe(
      "45 more credits, 5 more metals: never at this income",
    );
    const oil = { resource: "oil", missing: 50, turns: null, noRoom: true } as const;
    expect(refusalText({ closed: null, lacking: [oil] })).toBe("50 more oil: no room for it");
    expect(refusalText({ closed: "Nobody listened to it", lacking: [credits] })).toBe("Nobody listened to it");
  });
});

describe("the button that ends the turn", () => {
  it("leads to the events that keep it from ending", () => {
    const crowded = { title: "No room left", about: "Landfall" };
    const shaft = { title: "The bottom of the shaft", about: null };
    expect(answerText([crowded])).toStrictEqual({ action: "Answer event", name: "No room left, Landfall" });
    expect(answerText([shaft])).toStrictEqual({ action: "Answer event", name: "The bottom of the shaft" });
    expect(answerText([crowded, shaft])).toStrictEqual({ action: "Answer 2 events", name: "No room left" });
  });
});

describe("the events of the default scenario", () => {
  it("ask for icons there are", () => {
    const scripts = DEFAULT_SCRIPTS.filter(({ name }) => name.startsWith("scenarios/default/events/"));
    const asked = scripts.flatMap(({ source }) =>
      source.split("\n").flatMap((line) => (/^\s*\/\//.test(line) ? [] : (line.match(/icon: "([^"]+)"/)?.[1] ?? []))),
    );
    expect(asked.length, "the events are there").toBeGreaterThan(5);
    expect(asked.filter((name) => !Object.hasOwn(icons, name))).toStrictEqual([]);
  });
});
