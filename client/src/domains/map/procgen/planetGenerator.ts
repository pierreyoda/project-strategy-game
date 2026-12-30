import type { MapLayout } from "../../game/session/protocol";
import type { HexMapData } from "../hexMap";

/** Highest supported seed, like `MAX_SEED` in the `procgen` crate. */
export const MAX_SEED = 0xffff_ffff - 256;
/** Bounds of the number of columns and of rows: `procgen` stores them as `i16`. */
export const MAX_MAP_SIZE = 1024;
/** Share of the map covered by the seas, like `ocean_coverage` in `MapGeneratorSettings::default`. */
export const DEFAULT_OCEAN_COVERAGE = 0.575;
/** Nations settled on a planet by default, like `nations` in `NationsGeneratorSettings::default`. */
export const DEFAULT_NATIONS = 8;
/** Nations in a duel, like `DUELISTS` in the `procgen` crate. */
export const DUELISTS = 2;
/**
 * The map a duel is played on, at the size that leaves room to grow and still has the two meet early.
 * Out of eight sizes compared, on 280 maps and in 60 games of a scripted general against the default AI:
 * - on the ground that is safely its own, each nation has the water and metals of a full-grown city on 92% of the
 *   maps; the oil or uranium as well on 11% only, so that the middle is worth fighting for;
 * - posts built one after another bring supply up to the rival by turn 45 in 90% of the games, typically on turn 24.
 *
 * At 42 x 28 a city can be fed on 70% of the maps only. At 60 x 40 it always can, mostly without the middle, and
 * supply is up to the rival by turn 45 in 5% of the games. Measure again once settlements can be founded, or when
 * what each side starts with, the divisions, the supply or the deposits change.
 */
export const DUEL_MAP = { layout: "duel", columns: 46, rows: 32, nations: DUELISTS } as const;
/** More nations than this is not a planet anyone would want to tune by hand. */
export const MAX_NATIONS = 64;

export type PlanetSettings = {
  seed: number;
  columns: number;
  rows: number;
  /** Share of the map covered by the seas, from 0 (no sea) to 1 (no land). */
  oceanCoverage: number;
  /** How many nations to settle on the planet: `DUELISTS` for a duel. */
  nations: number;
  layout: MapLayout;
};

/** How the siting of the nations went, like `NationsReportWire` in the `wasm_bridge` crate. */
export type NationsReport = {
  spacingRequested: number;
  spacingFinal: number;
  relaxations: number;
  unplaced: number;
  unclaimedLand: number;
};

/**
 * The nations of a planet, like `GeneratedNationsView` in the `wasm_bridge` crate: tile buffers laid
 * out like the map's, per-nation buffers in nation order.
 */
export type PlanetNations = {
  /** Nation whose sphere of influence holds each tile, `NO_NATION` where none. */
  tileSphere: Uint16Array;
  /** Nation owning each tile on turn 1, `NO_NATION` where none. */
  tileOwner: Uint16Array;
  /** Row-major tile index of each nation's capital. */
  capitals: Uint32Array;
  /** Habitability of each nation's capital site. */
  siteScores: Float32Array;
  report: NationsReport;
};

/** How good a duel a map makes, like `DuelReportWire` in the `wasm_bridge` crate. Scores go from 0 to 1. */
export type DuelReport = {
  score: number;
  /** Planets drawn before this one was settled for. */
  drafts: number;
  themes: {
    name: string;
    score: number;
    /** The criteria off their target, in words. */
    misses: string[];
  }[];
};

/** A planet with its nations. */
export type GeneratedPlanetData = {
  map: HexMapData;
  nations: PlanetNations;
  /** `null` for a planet that is no duel. */
  duel: DuelReport | null;
};

/** Message from the main thread to `planet.worker.ts`. */
export type PlanetGeneratorRequest = {
  settings: PlanetSettings;
};

/** Messages from `planet.worker.ts` to the main thread. */
export type PlanetGeneratorResponse =
  | { type: "progress"; percentage: number }
  | { type: "done"; planet: GeneratedPlanetData }
  | { type: "error"; message: string };

/** Why the given settings cannot generate a planet, if they cannot. */
export const validatePlanetSettings = ({
  seed,
  columns,
  rows,
  oceanCoverage,
  nations,
  layout,
}: PlanetSettings): string | null => {
  if (!Number.isInteger(seed) || seed < 0 || seed > MAX_SEED) {
    return `The seed must be an integer from 0 to ${MAX_SEED}.`;
  }
  const isValidSize = (size: number) => Number.isInteger(size) && size >= 1 && size <= MAX_MAP_SIZE;
  if (!isValidSize(columns) || !isValidSize(rows)) {
    return `The columns and the rows must be integers from 1 to ${MAX_MAP_SIZE}.`;
  }
  if (!Number.isFinite(oceanCoverage) || oceanCoverage < 0 || oceanCoverage > 1) {
    return "The ocean coverage must be a share from 0 to 1.";
  }
  if (!Number.isInteger(nations) || nations < 1 || nations > MAX_NATIONS) {
    return `The nations must be an integer from 1 to ${MAX_NATIONS}.`;
  }
  if (layout === "duel" && nations !== DUELISTS) {
    return `A duel is fought by ${DUELISTS} nations.`;
  }
  return null;
};

export type PlanetGenerator = {
  /**
   * Generate a planet, cancelling the generation in progress if any: its promise is then rejected with
   * an `AbortError`.
   */
  generate: (settings: PlanetSettings, onProgress?: (percentage: number) => void) => Promise<GeneratedPlanetData>;
  /** Cancel the generation in progress if any, and release the worker. */
  dispose: () => void;
};

/**
 * Generates planets with the WASM bridge in a Web Worker, so as not to block the UI.
 *
 * The generation is a single call to the WASM bridge, which cannot be interrupted: cancelling it means
 * terminating the worker, and spawning another one for the next generation.
 */
export const createPlanetGenerator = (): PlanetGenerator => {
  let worker: Worker | null = null;
  let cancelGeneration: (() => void) | null = null;

  const cancel = () => {
    cancelGeneration?.();
    cancelGeneration = null;
  };

  return {
    generate: (settings, onProgress) => {
      cancel();
      const error = validatePlanetSettings(settings);
      if (error) {
        return Promise.reject(new RangeError(error));
      }

      const generationWorker = (worker ??= new Worker(new URL("./planet.worker.ts", import.meta.url), {
        type: "module",
      }));
      return new Promise((resolve, reject) => {
        const settle = () => {
          cancelGeneration = null;
          generationWorker.onmessage = null;
          generationWorker.onerror = null;
        };
        cancelGeneration = () => {
          settle();
          generationWorker.terminate();
          worker = null;
          reject(new DOMException("The planet generation was cancelled.", "AbortError"));
        };
        generationWorker.onmessage = ({ data: response }: MessageEvent<PlanetGeneratorResponse>) => {
          if (response.type === "progress") {
            onProgress?.(response.percentage);
            return;
          }
          settle();
          if (response.type === "done") {
            resolve(response.planet);
          } else {
            reject(new Error(response.message));
          }
        };
        // the worker itself failed, for instance to load the WASM bridge: it cannot be reused
        generationWorker.onerror = (event) => {
          event.preventDefault();
          settle();
          generationWorker.terminate();
          worker = null;
          reject(new Error(`The planet generator failed: ${event.message}`));
        };
        generationWorker.postMessage({ settings } satisfies PlanetGeneratorRequest);
      });
    },
    dispose: () => {
      cancel();
      worker?.terminate();
      worker = null;
    },
  };
};
