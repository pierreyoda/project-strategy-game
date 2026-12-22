import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GameSessionHandle } from "../session/gameSession";
import type { WorldSnapshotData } from "../session/protocol";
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
const SECOND_UNIT = 2;
const PLAIN = 5;
const ROW: TestTile[] = Array.from({ length: COLUMNS }, (_, index) => ({
  owner: VIEWER,
  settlement: index === CAPITAL,
  unit: index === CAPITAL || index === SECOND_UNIT,
}));

describe("what a click and Escape do", () => {
  let game: ActiveGame;
  const click = (index: number) => game.selectOrInspect({ col: index % COLUMNS, row: Math.floor(index / COLUMNS) });

  beforeEach(async () => {
    snapshot = snapshotOf(COLUMNS, {}, ROW);
    game = createActiveGame();
    await game.startNewGame();
  });

  it("selects the unit on a tile first, and shows its tile on a second click", async () => {
    await click(CAPITAL);
    expect(game.selected?.tile).toBe(CAPITAL);
    expect(game.inspected).toBeNull();

    await click(CAPITAL);
    expect(game.selected?.tile, "still selected").toBe(CAPITAL);
    expect(game.inspected?.index).toBe(CAPITAL);
  });

  it("shows any other tile straight away, the unit staying selected", async () => {
    await click(CAPITAL);
    await click(PLAIN);
    expect(game.selected?.tile).toBe(CAPITAL);
    expect(game.inspected?.index).toBe(PLAIN);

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
    expect([game.gridOpen, game.inspected?.index]).toStrictEqual([false, PLAIN]);
    game.escape();
    expect([game.inspected, game.selected?.tile]).toStrictEqual([null, CAPITAL]);
    game.escape();
    expect([game.selected, game.lens.kind]).toStrictEqual([null, "political"]);
    game.escape();
    expect(game.lens.kind).toBe("none");
  });

  it("shows the tile a panel leads to", async () => {
    await click(CAPITAL);
    game.inspect(PLAIN);
    expect(game.inspected?.index).toBe(PLAIN);
  });
});
