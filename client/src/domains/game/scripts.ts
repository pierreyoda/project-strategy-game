/**
 * The scripts a new game is started with, bundled from the repository's `scripts/` folder. Every file is a script of
 * its own, which has nothing of another it does not import: `import "common/map" as map;` for `scripts/common/map.rhai`.
 *
 * The Rust tests `include_str!` the very same files. The bridge compiles what it is sent and embeds
 * nothing, so modding and hot reload will change who fills this list, never the bridge.
 */

import type { ScriptSource } from "./session/protocol";

const ROOT = "../../../../scripts/";

// Vite reads this call as it bundles: the paths and the options have to be written out
const FILES = import.meta.glob<string>(
  [
    "../../../../scripts/common/*.rhai",
    "../../../../scripts/ai/common/*.rhai",
    "../../../../scripts/ai/default/*.rhai",
    "../../../../scripts/ai/raiders/*.rhai",
    "../../../../scripts/alerts/default/*.rhai",
    "../../../../scripts/scenarios/default/*.rhai",
    "../../../../scripts/scenarios/default/events/*.rhai",
  ],
  { query: "?raw", import: "default", eager: true },
);

/**
 * The scripts the game itself calls: the default scenario, the default AI playing every nation but the player's - an
 * economy, and an army - the one playing the raiders, and what the player is alerted to. The others are the modules they import.
 */
const CALLED: Partial<Record<string, ScriptSource["kind"]>> = {
  "scenarios/default/scenario": "scenario",
  "ai/default/plan": "ai",
  "ai/raiders/plan": "raiders",
  "alerts/default/alerts": "alerts",
};

export const DEFAULT_SCRIPTS: readonly ScriptSource[] = Object.entries(FILES).map(([path, source]) => {
  const name = path.slice(ROOT.length, -".rhai".length);
  return { name, kind: CALLED[name] ?? "module", source };
});
