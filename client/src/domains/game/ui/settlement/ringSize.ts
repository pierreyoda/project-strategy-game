/** Size of a settlement's tiles in the dock, in CSS pixels: what the map is asked to picture of its ground. */
export type RingSize = { width: number; height: number; hexHeight: number };

/** Seven tiles, large; then nineteen, as wide as the dock takes them. */
const SEVEN: RingSize = { width: 336, height: 284, hexHeight: 112 };
const NINETEEN: RingSize = { width: 336, height: 312, hexHeight: 76 };

/** The size that shows so many rings of tiles around a settlement. */
export const ringSizeOf = (rings: number): RingSize => (rings > 1 ? NINETEEN : SEVEN);
