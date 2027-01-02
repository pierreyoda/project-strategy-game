import { describe, expect, it } from "vitest";

import { nationColor } from "../nations";
import type { GameEvent, UnitOrders, UnitPrize } from "../session/protocol";
import { captureNoteOf, captureOf, flaggedTilesOf, prizeOn } from "./conquest";
import { RIVAL, type TestTile, VIEWER, worldOf } from "./testWorld";

const NORTHGATE = 2;
const NODE = 4;
/** Four tiles of a rival's, its settlement and its outpost on two of them. */
const TILES: TestTile[] = [
  { owner: VIEWER },
  { owner: RIVAL },
  { owner: RIVAL, settlement: true },
  { owner: RIVAL },
  { owner: RIVAL, building: [0, 1, 0, 0, 0] },
];
const world = (tiles = TILES) =>
  worldOf(tiles.length, { settlements: [{ id: NORTHGATE, name: "Northgate", holdings: null }] }, tiles);

const HURT = { leaving: 30, razed: false };
const REFUSAL = "it takes a division with 3 active companies";
const prize = (rest: Partial<UnitPrize>) =>
  ({
    tile: NORTHGATE,
    settlement: null,
    outpost: null,
    lair: null,
    aftermath: HURT,
    refusal: null,
    ...rest,
  }) as UnitPrize;
const orders = (...prizes: UnitPrize[]): UnitOrders => ({
  targets: [],
  prizes,
  replacement: { type: "noneLost" },
  returned: {},
});

describe("what a unit can take", () => {
  it("is called by its name, a settlement's or the kind of the outpost", () => {
    const both = orders(prize({ settlement: NORTHGATE }), prize({ tile: NODE, outpost: 0 }));
    expect(prizeOn(world(), both, NORTHGATE)).toStrictEqual({
      tile: NORTHGATE,
      name: "Northgate",
      kind: "settlement",
      aftermath: HURT,
      refusal: null,
    });
    expect(prizeOn(world(), both, NODE)).toMatchObject({ name: "Mine", kind: "outpost" });
    expect(prizeOn(world(), both, 1), "nothing there").toBeNull();
    expect(prizeOn(world(), null, NORTHGATE), "no unit selected").toBeNull();
  });

  it("may be a lair, which is cleared rather than taken", () => {
    const lair = orders(prize({ tile: NODE, lair: 0 }));
    expect(prizeOn(world(), lair, NODE)).toMatchObject({ name: "Mine", kind: "lair" });
    expect(flaggedTilesOf(lair)).toStrictEqual([NODE]);
  });

  it("has a flag, but for what the unit cannot take: that only says why", () => {
    const worn = prize({ settlement: NORTHGATE, aftermath: null, refusal: REFUSAL } as Partial<UnitPrize>);
    expect(flaggedTilesOf(orders(worn, prize({ tile: NODE, outpost: 0 })))).toStrictEqual([NODE]);
    expect(prizeOn(world(), orders(worn), NORTHGATE)?.refusal).toBe(REFUSAL);
    expect(flaggedTilesOf(null)).toStrictEqual([]);
  });
});

describe("what the map says of a capture", () => {
  const taken: GameEvent = {
    type: "settlementTaken",
    nation: VIEWER,
    from: RIVAL,
    settlement: NORTHGATE,
    tile: NORTHGATE,
    left: 1360,
  };

  it("is its name, who left, and the land that changed hands", () => {
    const capture = captureOf(world(), taken);
    if (!capture) {
      throw new Error("it is the viewer's");
    }
    const after = world(TILES.map((tile, index) => (index === NODE ? tile : { ...tile, owner: VIEWER })));
    expect(captureNoteOf(after, capture)).toStrictEqual({
      words: [
        {
          tile: NORTHGATE,
          lines: [
            { text: "Northgate taken", tone: "neutral", size: "large" },
            { text: "−1,360 people", tone: "danger", size: "small" },
          ],
        },
      ],
      trail: null,
      glow: { tiles: [1, 2, 3], color: nationColor(VIEWER) },
    });
  });

  it("is what was found in a lair that was cleared", () => {
    const cleared: GameEvent = {
      type: "lairCleared",
      nation: VIEWER,
      from: RIVAL,
      building: 0,
      tile: NODE,
      level: 2,
      came: [
        { type: "gain", resource: "credits", amount: 1400, lost: 0 },
        { type: "research", points: 30, lost: 0 },
      ],
    };
    expect(captureOf(world(), cleared)?.lines).toStrictEqual([
      { text: "Mine cleared", tone: "neutral", size: "large" },
      { text: "+1,400 credits", tone: "neutral", size: "small" },
      { text: "+30 research", tone: "neutral", size: "small" },
    ]);
    expect(captureOf(world(), { ...cleared, nation: RIVAL })).toBeNull();
  });

  it("is what raiders razed", () => {
    const razed: GameEvent = { type: "outpostRazed", nation: VIEWER, from: RIVAL, building: 0, tile: NODE };
    expect(captureOf(world(), razed)?.lines).toStrictEqual([{ text: "Mine razed", tone: "danger", size: "large" }]);
    expect(captureOf(world(), { ...razed, nation: RIVAL })).toBeNull();
  });

  it("is nothing for what a rival takes: an alert tells of it", () => {
    expect(captureOf(world(), { ...taken, nation: RIVAL, from: VIEWER })).toBeNull();
    expect(captureOf(world(), { type: "gameWon", nation: VIEWER })).toBeNull();
  });

  it("leaves out people when nobody left, as with an outpost", () => {
    const outpost: GameEvent = { type: "outpostTaken", nation: VIEWER, from: RIVAL, building: 0, tile: NODE };
    expect(captureOf(world(), outpost)?.lines).toStrictEqual([{ text: "Mine taken", tone: "neutral", size: "large" }]);
    expect(captureOf(world(), { ...taken, left: 0 })?.lines).toHaveLength(1);
  });
});
