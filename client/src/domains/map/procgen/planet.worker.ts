import type { HexMapData } from "../hexMap";
import type {
  DuelReport,
  NationsReport,
  PlanetGeneratorRequest,
  PlanetGeneratorResponse,
  PlanetNations,
} from "./planetGenerator";

// Imported lazily: instantiating the WASM bridge relies on top-level await, during which a module worker
// already receives messages, before a static import would let `onmessage` be set.
const bridge = import("../../../../../wasm-pkg");

const respond = (response: PlanetGeneratorResponse, transfer: Transferable[] = []) =>
  postMessage(response, { transfer });

onmessage = async ({ data: { settings } }: MessageEvent<PlanetGeneratorRequest>) => {
  try {
    const { procgen_generate_duel, procgen_generate_planet } = await bridge;
    const generate = settings.layout === "duel" ? procgen_generate_duel : procgen_generate_planet;
    const planet = generate(settings.seed, settings.columns, settings.rows, settings.oceanCoverage, (percentage) =>
      respond({ type: "progress", percentage }),
    );
    let map: HexMapData;
    let nations: PlanetNations;
    let duel: DuelReport | null;
    try {
      const report = planet.duelReport;
      duel = report === undefined ? null : (JSON.parse(report) as DuelReport);
      map = {
        columns: planet.columns,
        rows: planet.rows,
        elevations: planet.elevations,
        terrain: planet.terrain,
        vegetation: planet.vegetation,
      };
      const settled = planet.nations(settings.seed, settings.nations);
      try {
        nations = {
          tileSphere: settled.tileSphere,
          tileOwner: settled.tileOwner,
          capitals: settled.capitals,
          siteScores: settled.siteScores,
          report: JSON.parse(settled.report) as NationsReport,
        };
      } finally {
        settled.free();
      }
    } finally {
      planet.free();
    }
    // moved to the main thread rather than copied
    respond({ type: "done", planet: { map, nations, duel } }, [
      map.elevations.buffer,
      map.terrain.buffer,
      ...(map.vegetation ? [map.vegetation.buffer] : []),
      nations.tileSphere.buffer,
      nations.tileOwner.buffer,
      nations.capitals.buffer,
      nations.siteScores.buffer,
    ]);
  } catch (error) {
    respond({ type: "error", message: error instanceof Error ? error.message : String(error) });
  }
};
