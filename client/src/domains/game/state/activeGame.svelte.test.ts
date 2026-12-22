import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GameSessionHandle } from "../session/gameSession";
import type { SettlementMeta, WorldSnapshotData } from "../session/protocol";
import { type ActiveGame, createActiveGame } from "./activeGame.svelte";
import { type TestTile, VIEWER, snapshotOf } from "./testWorld";

/** The world the session answers with, in place of a simulation in a worker. */
let snapshot: WorldSnapshotData;

vi.mock("../session/gameSession", () => ({
  createGameSession: (): GameSessionHandle => ({
    start: () => Promise.resolve({ localPlayer: VIEWER, turn: 1, version: 1 }),
    submit: () => Promise.resolve(null),
    endTurn: () => Promise.resolve({ type: "complete", turn: 2, version: 2 }),
    cancelTurn: () => {},
    snapshot: () => Promise.resolve({ kind: "full", snapshot }),
    project: () => Promise.resolve({ kind: "full", snapshot }),
    reachable: () => Promise.resolve(null),
    subscribe: () => () => {},
    dispose: () => {},
  }),
}));

const COLUMNS = 8;
/** A row of the viewer's land: the capital with a unit on it, and another unit two tiles away. */
const CAPITAL = 0;
/** Of the capital's ring: the map wraps around. */
const NEXT = 1;
const ACROSS_SEAM = COLUMNS - 1;
const SECOND_UNIT = 2;
const PLAIN = 5;
const ROW: TestTile[] = Array.from({ length: COLUMNS }, (_, index) => ({
  owner: VIEWER,
  settlement: index === CAPITAL,
  unit: index === CAPITAL || index === SECOND_UNIT,
}));
const LANDFALL: SettlementMeta = {
  id: CAPITAL,
  name: "Landfall",
  holdings: { districts: [], own: { electricity: -1 }, buildings: [] },
};

describe("what a click and Escape do", () => {
  let game: ActiveGame;
  const click = (index: number) => game.selectOrInspect({ col: index % COLUMNS, row: Math.floor(index / COLUMNS) });

  beforeEach(async () => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL] }, ROW);
    game = createActiveGame();
    await game.startNewGame();
  });

  it("selects the unit on a tile first, and shows its tile on a second click", async () => {
    await click(CAPITAL);
    expect(game.selected?.tile).toBe(CAPITAL);
    expect(game.inspected).toBeNull();

    await click(CAPITAL);
    expect(game.selected?.tile, "still selected").toBe(CAPITAL);
    expect(game.inspected?.details.index).toBe(CAPITAL);
  });

  it("shows any other tile straight away, the unit staying selected", async () => {
    await click(CAPITAL);
    await click(PLAIN);
    expect(game.selected?.tile).toBe(CAPITAL);
    expect(game.inspected?.details.index).toBe(PLAIN);

    await click(SECOND_UNIT);
    expect(game.selected?.tile).toBe(SECOND_UNIT);
    expect(game.inspected, "another unit takes the tile's place").toBeNull();
  });

  it("closes the last thing opened on Escape: the grid panel, the tile, the unit, the lens", async () => {
    game.toggleLens("political");
    await click(CAPITAL);
    await click(PLAIN);
    game.toggleGrid();

    game.escape();
    expect([game.gridOpen, game.inspected?.details.index]).toStrictEqual([false, PLAIN]);
    game.escape();
    expect([game.inspected, game.selected?.tile]).toStrictEqual([null, CAPITAL]);
    game.escape();
    expect([game.selected, game.lens.kind]).toStrictEqual([null, "political"]);
    game.escape();
    expect(game.lens.kind).toBe("none");
  });

  it("shows the tile a panel leads to", async () => {
    await click(CAPITAL);
    game.showTile(PLAIN);
    expect(game.inspected?.details.index).toBe(PLAIN);
  });

  describe("with a settlement open", () => {
    const shown = () => ({
      open: game.settlement?.name ?? null,
      inHand: game.inHand?.details.index ?? null,
      inspected: game.inspected?.details.index ?? null,
      selected: game.selected?.tile ?? null,
    });

    it("opens it on its own tile or on one of its ring, the bar making way", async () => {
      await click(NEXT);
      expect(shown()).toStrictEqual({ open: null, inHand: null, inspected: NEXT, selected: null });
      game.openSettlement(CAPITAL, NEXT);
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: NEXT, inspected: null, selected: null });
      game.openSettlement(CAPITAL);
      expect(shown()).toMatchObject({ inHand: CAPITAL });
      game.closeSettlement();
      expect(shown()).toStrictEqual({ open: null, inHand: null, inspected: null, selected: null });
    });

    it("takes a tile of its ring in hand, and leaves any other to the bar beside it", async () => {
      game.openSettlement(CAPITAL);
      await click(ACROSS_SEAM);
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: ACROSS_SEAM, inspected: null, selected: null });
      await click(PLAIN);
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: ACROSS_SEAM, inspected: PLAIN, selected: null });
      await click(NEXT);
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: NEXT, inspected: null, selected: null });
    });

    it("both selects a unit on its ring and takes the tile in hand", async () => {
      game.openSettlement(CAPITAL, NEXT);
      await click(CAPITAL);
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: CAPITAL, inspected: null, selected: CAPITAL });
      await click(SECOND_UNIT);
      expect(shown(), "not of the ring").toMatchObject({ inHand: CAPITAL, inspected: null, selected: SECOND_UNIT });
    });

    it("shows the tile a panel leads to in the dock when it is one of its own, in the bar when not", () => {
      game.openSettlement(CAPITAL);
      game.showTile(NEXT);
      expect(shown()).toMatchObject({ inHand: NEXT, inspected: null });
      game.showTile(PLAIN);
      expect(shown()).toMatchObject({ inHand: NEXT, inspected: PLAIN });
    });

    it("closes on Escape after the bar beside it, and before the unit", async () => {
      await click(CAPITAL);
      game.openSettlement(CAPITAL);
      await click(PLAIN);
      game.toggleGrid();

      game.escape();
      expect(game.gridOpen).toBe(false);
      game.escape();
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: CAPITAL, inspected: null, selected: CAPITAL });
      game.escape();
      expect(shown()).toStrictEqual({ open: null, inHand: null, inspected: null, selected: CAPITAL });
      game.escape();
      expect(shown().selected).toBeNull();
    });

    it("does not follow into another game", async () => {
      game.openSettlement(CAPITAL);
      await game.startNewGame();
      expect(shown()).toStrictEqual({ open: null, inHand: null, inspected: null, selected: null });
    });
  });
});
