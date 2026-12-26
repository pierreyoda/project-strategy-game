import { readdirSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { DEFAULT_MAP_LOOK } from "./mapLook";
import { TERRAIN_TILES, pickForestVariant, pickTileIsDecorated, pickTileVariant } from "./tileset";

describe("terrain artwork", () => {
  it("uses every shipped overlay and references only available frames", () => {
    const files = readdirSync("raw-assets/features{m}{tps}").filter((name) => name.endsWith(".png"));
    const names = Object.values(TERRAIN_TILES).flatMap(({ base, decorated, forest }) => [
      ...base,
      ...decorated,
      ...forest,
    ]);
    expect(names.sort()).toEqual(files.sort());
  });
  it("can draw each variation on the map, consistently across redraws", () => {
    for (const tiles of Object.values(TERRAIN_TILES)) {
      const seen = new Set<string>();
      for (let i = 0; i < 4096; i++) {
        const coords = { col: i % 64, row: Math.floor(i / 64) };
        if (tiles.feature || pickTileIsDecorated(tiles, coords, DEFAULT_MAP_LOOK)) {
          const name = pickTileVariant(tiles, coords, DEFAULT_MAP_LOOK);
          seen.add(name);
          expect(pickTileVariant(tiles, { ...coords }, DEFAULT_MAP_LOOK)).toBe(name);
        }
        if (tiles.forest.length) seen.add(pickForestVariant(tiles, coords));
      }
      expect(seen).toEqual(new Set([...tiles.base, ...tiles.decorated, ...tiles.forest]));
    }
  });
});
