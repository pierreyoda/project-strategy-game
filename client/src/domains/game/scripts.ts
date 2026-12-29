/**
 * The scripts a new game is started with, bundled from the repository's `scripts/` folder: a folder to a script,
 * and every `.rhai` file in it. Those of `scripts/common/` and `scripts/ai/common/` are modules, for the others to
 * import: `import "common/map" as map;`.
 *
 * The Rust tests `include_str!` the very same files. The bridge compiles what it is sent and embeds
 * nothing, so modding and hot reload will change who fills this list, never the bridge.
 */

import type { ScriptFile, ScriptSource } from "./session/protocol";

// Vite reads these calls as it bundles: the options have to be written out in each
const COMMON = import.meta.glob<string>("../../../../scripts/common/*.rhai", {
  query: "?raw",
  import: "default",
  eager: true,
});
const AI_COMMON = import.meta.glob<string>("../../../../scripts/ai/common/*.rhai", {
  query: "?raw",
  import: "default",
  eager: true,
});
const AI = import.meta.glob<string>("../../../../scripts/ai/default/*.rhai", {
  query: "?raw",
  import: "default",
  eager: true,
});
const ALERTS = import.meta.glob<string>("../../../../scripts/alerts/default/*.rhai", {
  query: "?raw",
  import: "default",
  eager: true,
});
const SCENARIO = import.meta.glob<string>("../../../../scripts/scenarios/default/*.rhai", {
  query: "?raw",
  import: "default",
  eager: true,
});

/**
 * The files of a script, by their names, in alphabetical order. The order matters: a game lists the templates of
 * its scenario as they are defined.
 */
const filesOf = (sources: Record<string, string>): readonly ScriptFile[] =>
  Object.keys(sources)
    .sort()
    .map((path) => ({ name: path.slice(path.lastIndexOf("/") + 1), source: sources[path] }));

/**
 * The default scenario, the default AI playing every nation but the player's - an economy, and an army - and
 * what the player is alerted to - with the modules they import.
 */
export const DEFAULT_SCRIPTS: readonly ScriptSource[] = [
  { name: "common", kind: "module", files: filesOf(COMMON) },
  { name: "ai/common", kind: "module", files: filesOf(AI_COMMON) },
  { name: "default", kind: "scenario", files: filesOf(SCENARIO) },
  { name: "default_ai", kind: "ai", files: filesOf(AI) },
  { name: "default", kind: "alerts", files: filesOf(ALERTS) },
];
