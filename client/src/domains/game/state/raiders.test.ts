import { describe, expect, it } from "vitest";

import { ownerColor } from "../nations";
import type { GameEvent, RaidMeta } from "../session/protocol";
import { lairOn, raidRoutesOf, sackOf } from "./raiders";
import { BANDITS, CAMP, CAMP_IN_SIGHT, RIVAL, type TestTile, type TestViewer, VIEWER, worldOf } from "./testWorld";

const raid = (overrides: Partial<RaidMeta> = {}): RaidMeta => ({
  from: BANDITS.id,
  target: 1,
  side: "east",
  setsOutIn: 3,
  lair: null,
  count: null,
  ...overrides,
});
const metaWith = (viewer: TestViewer) => worldOf(6, { others: [BANDITS], ...viewer }, Array(6).fill({})).meta;

describe("the raids on the map", () => {
  const routes = (...raids: RaidMeta[]) => raidRoutesOf(metaWith({ raids }));

  it("come from their lair in the color of its raiders, or from a side while nobody knows it", () => {
    const [known, unknown] = routes(raid({ lair: 5 }), raid({ side: "north" }));
    expect(known).toStrictEqual({
      target: 1,
      from: 5,
      side: { x: 1, y: 0 },
      color: ownerColor([BANDITS], BANDITS.id),
      label: "Sets out in 3 turns",
      tone: "warning",
    });
    expect(unknown).toMatchObject({ from: null, side: { x: 0, y: -1 } });
  });

  it("say when they set out", () => {
    const labels = routes(raid({ setsOutIn: 2 }), raid({ setsOutIn: 1 }), raid({ setsOutIn: 0 }));
    expect(labels.map(({ label }) => label)).toStrictEqual(["Sets out in 2 turns", "Sets out next turn", "On its way"]);
  });

  it("are the same empty list as long as there are none", () => {
    expect(routes()).toBe(routes());
    expect(raidRoutesOf(null)).toBe(routes());
  });
});

describe("a lair", () => {
  const TILES: TestTile[] = [{}, { owner: BANDITS.id, building: [CAMP, 2, 0, 0, 0] }];
  const worldWith = (camp = CAMP_IN_SIGHT) => worldOf(2, { others: [BANDITS], lairs: [camp] }, TILES);

  it("tells what goes on there while it is in sight, and what its raiders stole apart", () => {
    expect(lairOn(worldWith(), 1)).toStrictEqual({
      tile: 1,
      name: "Bandit camp",
      level: 2,
      levels: 3,
      color: ownerColor([BANDITS], BANDITS.id),
      sends: 4,
      finds: [
        { resource: "credits", amount: 564, stolen: 164, lost: 0 },
        // there is no room for all of it
        { resource: "metals", amount: 200, stolen: 0, lost: 50 },
      ],
      truce: null,
      seen: { strength: 320, keeps: 400, risesIn: 18, guards: [{ name: "Infantry division", count: 2 }] },
    });
  });

  it("keeps it to itself out of sight", () => {
    const finds = [{ type: "research", points: 30, lost: 10 } as const];
    expect(lairOn(worldWith({ ...CAMP_IN_SIGHT, finds, seen: null }), 1)).toMatchObject({
      level: 2,
      finds: [{ resource: "research", amount: 40, stolen: 0, lost: 10 }],
      seen: null,
    });
  });

  it("says for how long its raiders were paid", () => {
    const truces = { [BANDITS.id]: 12 };
    const paid = worldOf(2, { others: [BANDITS], lairs: [CAMP_IN_SIGHT], truces }, TILES);
    expect(lairOn(paid, 1)?.truce).toBe(12);
  });

  it("is nowhere else", () => {
    expect(lairOn(worldWith(), 0)).toBeNull();
    expect(lairOn(worldOf(2, { others: [BANDITS] }, TILES), 1), "nothing is known of it").toBeNull();
  });
});

describe("a sack", () => {
  const TOWN = 0;
  const TILES: TestTile[] = [
    { owner: VIEWER, settlement: true },
    { owner: BANDITS.id, building: [CAMP, 1, 0, 0, 0] },
  ];
  const settlements = [{ id: TOWN, name: "Northgate", holdings: null }];
  const sacked = {
    type: "settlementSacked",
    nation: VIEWER,
    from: BANDITS.id,
    settlement: TOWN,
    tile: TOWN,
    stolen: { credits: 164 },
    left: 600,
    razed: ["mine"],
  } satisfies GameEvent;
  const told = (raids: RaidMeta[], event: GameEvent = sacked) =>
    sackOf(worldOf(2, { settlements, raids, others: [BANDITS] }, TILES), event);

  it("is told of by name, with the lair of the raid if anybody knows of it", () => {
    expect(told([raid({ target: TOWN, lair: 1 })])).toStrictEqual({
      settlement: TOWN,
      tile: TOWN,
      name: "Northgate",
      by: "Bandits",
      color: ownerColor([BANDITS], BANDITS.id),
      left: 600,
      stolen: { credits: 164 },
      razed: ["Mine"],
      lair: { tile: 1, name: "Bandit camp" },
    });
    expect(told([raid({ target: TOWN })])?.lair).toBeNull();
    expect(told([])?.lair).toBeNull();
  });

  it("is a rival's own to know", () => {
    expect(told([], { ...sacked, nation: RIVAL })).toBeNull();
    expect(told([], { type: "turnStarted", turn: 2 })).toBeNull();
  });
});
