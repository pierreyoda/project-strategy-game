import { type GameSessionHandle, createGameSession } from "./gameSession";
import type { GameCommand, NewGameSettings } from "./protocol";

/**
 * Keeps the game in progress through the hot reloads of a development build, each of which would otherwise
 * start another. There are two kinds:
 *
 * - code swapped in place: the view is let go and mounted anew in the same breath, and takes over the session
 *   its former self was about to close;
 * - a page the dev server reloads, once art is packed again, the simulation rebuilt or the worker's own code
 *   changed: the session goes with its worker. The game is played again from its settings and every move made
 *   since, which leads to the same world - as long as the rules are not what changed.
 *
 * A game keeps the scripts it was started with: a script changed since is for the next one. A page reloaded by
 * hand starts a new game, and a release build has none of this.
 */

/** What it takes to play a game again. */
export type PlayedGame = { settings: NewGameSettings; moves: (GameCommand | { type: "endTurn" })[] };

export type HeldSession<View> = {
  session: GameSessionHandle;
  /** How the game in progress was being looked at, `null` when the session has none. */
  kept: View | null;
  /** Settles once the session has that game again. Rejects when it cannot be played again. */
  caughtUp: Promise<void>;
  /** Let the session go: for good, unless a view mounted at once takes it over. */
  release: () => void;
};

/** Open a session, or take over the one in progress. `viewNow` is asked for what to keep of the view, as JSON. */
export type HoldSession = <View>(viewNow: () => View) => HeldSession<View>;

type HotContext = Pick<NonNullable<ImportMeta["hot"]>, "data" | "on">;

/** A session, along with what was played in it. */
type RecordedSession = { session: GameSessionHandle; played: () => PlayedGame | null; caughtUp: Promise<void> };

const STORAGE_KEY = "asterra:reloaded-game";
export const hasReloadedGame = () => !!import.meta.hot && sessionStorage.getItem(STORAGE_KEY) !== null;

const playAgain = async (session: GameSessionHandle, { settings, moves }: PlayedGame) => {
  await session.start(settings);
  for (const move of moves) {
    // one that new rules refuse is left out
    await (move.type === "endTurn" ? session.endTurn() : session.submit(move));
  }
};

/** Record what is played in a session, starting with a game to play again in it, if any. */
const recorded = (session: GameSessionHandle, again: PlayedGame | null): RecordedSession => {
  let played = again;
  let catchingUp = again !== null;
  const caughtUp = again ? playAgain(session, again).finally(() => (catchingUp = false)) : Promise.resolve();
  return {
    played: () => played,
    caughtUp,
    session: {
      ...session,
      start: async (settings) => {
        const game: PlayedGame = { settings, moves: [] };
        played = game;
        try {
          return await session.start(settings);
        } catch (error) {
          played = null;
          throw error;
        }
      },
      submit: async (command) => {
        const game = played;
        const rejection = await session.submit(command);
        if (!rejection) {
          game?.moves.push(command);
        }
        return rejection;
      },
      endTurn: async () => {
        const game = played;
        const outcome = await session.endTurn();
        // one interrupted has not been played: it is ended again
        if (outcome.type === "complete") {
          game?.moves.push({ type: "endTurn" });
        }
        return outcome;
      },
      // what is played again was told the first time
      subscribe: (listener) => session.subscribe((notification) => catchingUp || listener(notification)),
    },
  };
};

export const keepingThrough = (hot: HotContext): HoldSession => {
  type Left = { recording: RecordedSession; view: unknown };
  type Stored = { played: PlayedGame; view: unknown };
  /** Outlives this module, which may be what is swapped. */
  const data = hot.data as {
    /** The session a view has just let go. */
    left?: Left;
    /** What to store of the game in progress for the page to be reloaded. */
    inProgress?: () => Stored | null;
  };

  const store = () => {
    const game = data.inProgress?.();
    if (game) {
      sessionStorage.setItem(STORAGE_KEY, JSON.stringify(game));
    }
  };
  hot.on("vite:beforeFullReload", store);
  // the dev server went away: the page is reloaded once it is back
  hot.on("vite:ws:disconnect", store);

  const takeStored = (): Stored | null => {
    const stored = sessionStorage.getItem(STORAGE_KEY);
    sessionStorage.removeItem(STORAGE_KEY);
    return stored ? (JSON.parse(stored) as Stored) : null;
  };

  return <View>(viewNow: () => View): HeldSession<View> => {
    const { left } = data;
    data.left = undefined;
    const stored = left ? null : takeStored();
    const recording = left?.recording ?? recorded(createGameSession(), stored?.played ?? null);
    const kept = recording.played() ? ((left ?? stored)?.view as View) : null;

    const inProgress = () => {
      const played = recording.played();
      return played && { played, view: viewNow() };
    };
    data.inProgress = inProgress;
    return {
      session: recording.session,
      kept,
      caughtUp: recording.caughtUp,
      release: () => {
        const leaving: Left = { recording, view: viewNow() };
        data.left = leaving;
        // a view swapped in place is mounted anew before anything else runs
        setTimeout(() => {
          if (data.left === leaving) {
            data.left = undefined;
            data.inProgress = undefined;
            recording.session.dispose();
          }
        });
      },
    };
  };
};

export const holdSession: HoldSession = import.meta.hot
  ? keepingThrough(import.meta.hot)
  : () => {
      const session = createGameSession();
      return { session, kept: null, caughtUp: Promise.resolve(), release: session.dispose };
    };
