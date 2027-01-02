import { describe, expect, it } from "vitest";

import { ownerColor } from "../nations";
import type { RaidMeta } from "../session/protocol";
import { raidRoutesOf } from "./raiders";
import { BANDITS, type TestViewer, worldOf } from "./testWorld";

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
