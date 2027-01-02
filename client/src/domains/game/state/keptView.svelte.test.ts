import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GameSessionHandle } from "../session/gameSession";
import type { SettlementMeta } from "../session/protocol";
import { type ActiveGame, createActiveGame } from "./activeGame.svelte";
import { VIEWER, holdingsOf, marketWith, snapshotOf } from "./testWorld";

const COLUMNS = 8;
const CAPITAL = 0;
const PLAIN = 5;
const LANDFALL: SettlementMeta = { id: CAPITAL, name: "Landfall", holdings: holdingsOf() };
const snapshot = snapshotOf(
  COLUMNS,
  { settlements: [LANDFALL], market: marketWith() },
  Array.from({ length: COLUMNS }, (_, index) => ({
    owner: VIEWER,
    settlement: index === CAPITAL,
    unit: index === CAPITAL,
  })),
);

/** How many games were started, and what the dev server is about to do. */
const { starts, listeners } = vi.hoisted(() => ({
  starts: { count: 0 },
  listeners: new Map<string, () => void>(),
}));

vi.mock("../session/gameSession", () => ({
  createGameSession: (): Partial<GameSessionHandle> => ({
    start: () => {
      starts.count++;
      return Promise.resolve({ localPlayer: VIEWER, turn: 1, version: 1 });
    },
    snapshot: () => Promise.resolve({ kind: "full", snapshot }),
    reachable: () => Promise.resolve(null),
    unitOrders: () => Promise.resolve(null),
    subscribe: () => () => {},
    dispose: () => {},
  }),
}));

vi.mock("../session/hotReload", async (original) => {
  const { keepingThrough } = await original<typeof import("../session/hotReload")>();
  const hot = { data: {}, on: (event: string, listener: () => void) => listeners.set(event, listener) };
  return { holdSession: keepingThrough(hot as unknown as Parameters<typeof keepingThrough>[0]) };
});

describe("a hot reload leaves the view as it was", () => {
  let game: ActiveGame;
  const place = { x: 120, y: 80, zoom: 2 };
  const shown = ({
    selected,
    inspected,
    settlement,
    lens,
    gridOpen,
    marketOpen,
    researchOpen,
    deal,
    camera,
    wholeMap,
  }: ActiveGame) => ({
    selected: selected?.tile,
    skipped: selected?.skipped,
    inspected: inspected?.details.index,
    settlement: settlement?.name,
    lens: lens.kind,
    gridOpen,
    marketOpen,
    researchOpen,
    deal,
    camera,
    wholeMap,
  });

  beforeEach(async () => {
    starts.count = 0;
    game = createActiveGame();
    await game.open();
    await game.selectOrInspect({ col: CAPITAL, row: 0 });
    game.openSettlement(CAPITAL);
    game.showTile(PLAIN);
    game.toggleLens("political");
    game.toggleGrid();
    game.toggleMarket();
    game.putInDeal("metals", 7);
    game.placeCamera(place);
    await game.toggleWholeMap();
  });

  const AS_IT_WAS = {
    selected: CAPITAL,
    skipped: false,
    inspected: PLAIN,
    settlement: "Landfall",
    lens: "political",
    gridOpen: true,
    marketOpen: true,
    researchOpen: false,
    deal: { metals: 7 },
    camera: place,
    wholeMap: true,
  };

  it("with the code swapped in place", async () => {
    game.dispose();
    const again = createActiveGame();
    await again.open();
    expect(again.seed).toBe(game.seed);
    expect(shown(again)).toStrictEqual(AS_IT_WAS);
    expect(starts.count, "the same game").toBe(1);
  });

  it("with the page reloaded, the session gone", async () => {
    listeners.get("vite:beforeFullReload")?.();
    // the page is gone without letting go of anything
    const again = createActiveGame();
    await again.open();
    expect(again.seed).toBe(game.seed);
    expect(shown(again)).toStrictEqual(AS_IT_WAS);
    expect(starts.count, "played again").toBe(2);
  });

  it("but not a new game", async () => {
    await game.startNewGame();
    expect([game.selected, game.inspected, game.camera, game.lens.kind]).toStrictEqual([null, null, null, "none"]);
  });
});
