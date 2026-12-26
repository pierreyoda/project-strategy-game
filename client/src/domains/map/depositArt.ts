import type { DepositLevel, DepositResource } from "./deposits";

/** A uses springs, seeps and outcrops. B uses standing drops and exposed facets. */
export const depositArt: Record<DepositResource, "A" | "B"> = { water: "A", oil: "A", metals: "B", uranium: "B" };

/** Centers and widths in the 1110 x 1280 frame, back to front. Shared by the sprite builder and particles. */
export const depositLayout: Record<DepositLevel, readonly [number, number, number][]> = {
  1: [[555, 675, 385]],
  2: [
    [385, 610, 389],
    [754, 742, 315],
  ],
  3: [
    [323, 556, 414],
    [790, 565, 387],
    [560, 892, 343],
  ],
};
