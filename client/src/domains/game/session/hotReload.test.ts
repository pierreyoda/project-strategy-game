import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GameSessionHandle, GameSessionListener, TurnOutcome } from "./gameSession";
import { type HeldSession, type HoldSession, keepingThrough } from "./hotReload";
import type { CommandRejection, GameCommand, NewGameSettings } from "./protocol";

/** Every session opened, as what it was asked, in order. */
const sessions: { asked: string[]; tell: GameSessionListener }[] = [];
/** The orders the rules refuse. */
let refused: string[] = [];
let outcome: TurnOutcome;
let startable = true;

vi.mock("./gameSession", () => ({
  createGameSession: (): Partial<GameSessionHandle> => {
    const listeners = new Set<GameSessionListener>();
    const tell: GameSessionListener = (notification) => listeners.forEach((listener) => listener(notification));
    const asked: string[] = [];
    sessions.push({ asked, tell });
    return {
      start: ({ seed }) => {
        asked.push(`start ${seed}`);
        return startable
          ? Promise.resolve({ localPlayer: 0, turn: 1, version: 1 })
          : Promise.reject(new Error("no such script"));
      },
      submit: (command) => {
        const name = nameOf(command);
        asked.push(name);
        return Promise.resolve(refused.includes(name) ? ({ kind: "notYourTurn" } as CommandRejection) : null);
      },
      endTurn: () => {
        asked.push("end turn");
        tell({ type: "events", events: [] });
        return Promise.resolve(outcome);
      },
      subscribe: (listener) => {
        listeners.add(listener);
        return () => listeners.delete(listener);
      },
      dispose: () => asked.push("dispose"),
    };
  },
}));

const nameOf = (command: GameCommand) => `${command.type} ${"building" in command ? command.building : ""}`;
const upgrade = (building: number): GameCommand => ({ type: "upgradeBuilding", building });
const SETTINGS: NewGameSettings = { seed: 7, columns: 60, rows: 40, scripts: [] };
const laterOn = () => new Promise((resolve) => setTimeout(resolve, 5));

/** What Vite gives a module: it outlives the module, but not the page. */
const newPage = () => {
  const listeners = new Map<string, () => void>();
  const hot = { data: {}, on: (event: string, listener: () => void) => listeners.set(event, listener) };
  return {
    hold: keepingThrough(hot as unknown as Parameters<typeof keepingThrough>[0]),
    fire: (event: string) => listeners.get(event)?.(),
  };
};

describe("a game through hot reloads", () => {
  let page: ReturnType<typeof newPage>;
  let first: HeldSession<string>;
  const hold = (by: HoldSession, view = "") => by(() => view);

  beforeEach(async () => {
    sessions.length = 0;
    refused = [];
    outcome = { type: "complete", turn: 2, version: 2 };
    startable = true;
    sessionStorage.clear();
    page = newPage();
    first = hold(page.hold, "zoomed in");
    await first.session.start(SETTINGS);
  });

  it("is new the first time", () => {
    expect(first.kept).toBeNull();
    expect(sessions.map(({ asked }) => asked)).toStrictEqual([["start 7"]]);
  });

  it("goes on in the same session when its view is mounted anew at once", async () => {
    first.release();
    const second = hold(page.hold);
    await second.caughtUp;
    await laterOn();
    expect(second.kept).toBe("zoomed in");
    expect(second.session).toBe(first.session);
    expect(sessions.map(({ asked }) => asked)).toStrictEqual([["start 7"]]);
  });

  it("is over when its view is let go for good", async () => {
    first.release();
    await laterOn();
    expect(sessions[0].asked).toStrictEqual(["start 7", "dispose"]);
    page.fire("vite:beforeFullReload");
    expect(hold(newPage().hold).kept, "nor does a reload bring it back").toBeNull();
  });

  it("is played again, move by move, on a page the dev server reloaded", async () => {
    refused = ["upgradeBuilding 2"];
    await first.session.submit(upgrade(1));
    await first.session.submit(upgrade(2));
    await first.session.endTurn();
    outcome = { type: "cancelled" };
    await first.session.endTurn();
    await first.session.submit(upgrade(3));
    page.fire("vite:beforeFullReload");

    // rules changed since refuse an order they took
    refused = ["upgradeBuilding 1"];
    outcome = { type: "complete", turn: 2, version: 2 };
    const reloaded = newPage();
    const second = hold(reloaded.hold, "zoomed out");
    const told = vi.fn();
    second.session.subscribe(told);
    await second.caughtUp;
    expect(second.kept).toBe("zoomed in");
    expect(sessions[1].asked).toStrictEqual(["start 7", "upgradeBuilding 1", "end turn", "upgradeBuilding 3"]);
    expect(told, "it was all told the first time").not.toHaveBeenCalled();

    await second.session.endTurn();
    expect(told, "what is new is told").toHaveBeenCalledTimes(1);
    reloaded.fire("vite:beforeFullReload");
    const third = hold(newPage().hold);
    await third.caughtUp;
    expect(third.kept).toBe("zoomed out");
    expect(sessions[2].asked).toHaveLength(5);
  });

  it("is kept whole by a page reloaded again before it caught up", async () => {
    await first.session.submit(upgrade(1));
    page.fire("vite:beforeFullReload");
    const reloaded = newPage();
    hold(reloaded.hold);
    reloaded.fire("vite:beforeFullReload");
    await hold(newPage().hold).caughtUp;
    expect(sessions[2].asked).toStrictEqual(["start 7", "upgradeBuilding 1"]);
  });

  it("is left behind by a page reloaded by hand", () => {
    expect(hold(newPage().hold).kept).toBeNull();
  });

  it("says so when it cannot be played again", async () => {
    page.fire("vite:beforeFullReload");
    startable = false;
    await expect(hold(newPage().hold).caughtUp).rejects.toThrow("no such script");
  });
});
