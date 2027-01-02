import type { NationMeta } from "./session/protocol";

/** What the nations of a world are called, by `NationId`. */
export type NationNames = readonly Pick<NationMeta, "id" | "name">[];

/** What a nation is called: by its number, only while there is no world to tell. */
export const nationName = (nations: NationNames, nation: number): string =>
  nations.find(({ id }) => id === nation)?.name ?? `Nation ${nation + 1}`;

/**
 * Colors the nations are drawn in, assigned by `NationId`.
 *
 * Picked to stay apart from the terrain palette of `terrain.ts`, and from one another under the fog,
 * which washes everything towards the background.
 */
export const NATION_COLORS = [
  0x4f9ddb, // blue
  0xd4604f, // red
  0x6fbf73, // green
  0xd9a441, // amber
  0xa77bcf, // violet
  0x46b8ac, // teal
  0xd47fb0, // pink
  0x9aa5b1, // steel
] as const;

/** The color of a nation, wrapping around once there are more nations than colors. */
export const nationColor = (nation: number): number => NATION_COLORS[nation % NATION_COLORS.length];

/** What tells raiders from the nations that play to win. */
export type NationSides = readonly Pick<NationMeta, "id" | "raiders">[];

/** The colors of the raiders, by the side they are of: none of a nation's, for nobody to take them for one. */
const RAIDER_COLORS: Partial<Record<string, number>> = {
  bandits: 0xb4552d, // rust
  aliens: 0x8b4fc4, // purple
};

/** The side of raiders a nation is, `null` for one that plays to win. */
export const raidersOf = (nations: NationSides, nation: number): string | null =>
  nations.find(({ id }) => id === nation)?.raiders ?? null;

/** The color of whoever has something: a nation's, or the one of the raiders it is. */
export const ownerColor = (nations: NationSides, nation: number): number => {
  const raiders = raidersOf(nations, nation);
  return (raiders === null ? undefined : RAIDER_COLORS[raiders]) ?? nationColor(nation);
};

/** A color, for CSS. */
export const cssColor = (color: number): string => `#${color.toString(16).padStart(6, "0")}`;

/** The color of a nation, for CSS. */
export const nationCssColor = (nation: number): string => cssColor(nationColor(nation));
