import type { OffsetCoords } from "./hexMap";
import type { MapLook } from "./mapLook";
import { TerrainKind } from "./terrain";
import { highlands, meadow, coast } from "./terrainArt";

/** Transparent overlays packed from raw-assets/features{m}{tps}/. */
export const FEATURES_BUNDLE = "features";

/**
 * Tiles of a terrain, as frame names in the features bundle.
 *
 * The `decorated` tiles show some details (rocks, stones...): they are picked less often than the `base` ones.
 * A terrain without a `feature` has no base tiles left to draw: the ground layer paints its ground.
 */
export type TerrainTiles = {
  base: string[];
  decorated: string[];
  /** Always draw a base overlay on bare tiles of this terrain. */
  feature: boolean;
  /**
   * Drawn instead of the others on a wooded tile of this terrain: trees, standing on the ground like
   * a feature. Lit from the upper left like the ridges, so never mirrored. Empty where nothing grows.
   */
  forest: string[];
};

/** Whether the given tile draws one of its terrain's decorated tiles, see `pickTileVariant`. */
export const pickTileIsDecorated = (
  tiles: { decorated: readonly unknown[] },
  coords: OffsetCoords,
  { decoratedShare }: Pick<MapLook, "decoratedShare">,
): boolean => tiles.decorated.length > 0 && tileRandom(coords, 1) < decoratedShare;

/** Pseudo-random number in [0, 1), always the same for the given tile and salt (hashed with "lowbias32"). */
const tileRandom = ({ col, row }: OffsetCoords, salt: number): number => {
  let hash = Math.imul(col, 0x27d4eb2d) ^ Math.imul(row, 0x165667b1) ^ salt;
  hash = Math.imul(hash ^ (hash >>> 16), 0x7feb352d);
  hash = Math.imul(hash ^ (hash >>> 15), 0x846ca68b);
  return ((hash ^ (hash >>> 16)) >>> 0) / 2 ** 32;
};

/**
 * Variant of a terrain's tiles to draw on the given tile: always the same one, so that the map looks the same
 * wherever and whenever it is drawn.
 */
export const pickTileVariant = <T>(
  tiles: { base: readonly T[]; decorated: readonly T[] },
  coords: OffsetCoords,
  { decoratedShare }: Pick<MapLook, "decoratedShare">,
): T => {
  const variants = pickTileIsDecorated(tiles, coords, { decoratedShare }) ? tiles.decorated : tiles.base;
  return variants[Math.floor(tileRandom(coords, 2) * variants.length)];
};

/** Variant of a terrain's forest tiles to draw on the given wooded tile, always the same one. */
export const pickForestVariant = <T>(tiles: { forest: readonly T[] }, coords: OffsetCoords): T =>
  tiles.forest[Math.floor(tileRandom(coords, 9) * tiles.forest.length)];

/** The tint of the given tile, a few percent under white, see `MapLook`. */
export const pickTileTint = (
  coords: OffsetCoords,
  { tintBrightness, tintHue }: Pick<MapLook, "tintBrightness" | "tintHue">,
): number => {
  const brightness = 1 - tintBrightness * tileRandom(coords, 5);
  const channel = (salt: number) => Math.round(255 * (brightness - tintHue * tileRandom(coords, salt)));
  return (channel(6) << 16) | (channel(7) << 8) | channel(8);
};

const frames = (names: string[]) => names.map((name) => name + ".png");

export const TERRAIN_TILES: Record<TerrainKind, TerrainTiles> = {
  [TerrainKind.DeepWater]: { feature: false, base: [], decorated: [], forest: [] },
  [TerrainKind.ShallowWater]: { feature: false, base: [], decorated: frames(coast.slice(0, 3)), forest: [] },
  [TerrainKind.Flat]: {
    feature: false,
    base: [],
    decorated: frames(meadow.slice(0, 5)),
    forest: frames(highlands.slice(0, 3)),
  },
  [TerrainKind.Hills]: {
    feature: true,
    base: frames([...highlands.slice(3, 6), meadow[5]]),
    decorated: [],
    forest: frames(meadow.slice(6)),
  },
  [TerrainKind.Mountains]: { feature: true, base: frames(highlands.slice(6)), decorated: [], forest: [] },
  [TerrainKind.Ice]: { feature: false, base: [], decorated: [], forest: [] },
  [TerrainKind.RoughIce]: { feature: true, base: frames(coast.slice(3)), decorated: [], forest: [] },
};
