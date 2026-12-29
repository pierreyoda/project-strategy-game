import type { Point } from "../../map/hexLayout";

/** Room left between a panel and what it hid, in CSS pixels. */
const MARGIN = 24;

/** What the camera shows: from where in the world, how large on the screen, and at which zoom. */
export type CameraView = { left: number; top: number; width: number; height: number; scale: number };

/** How a tile is brought into view: see `GameView`'s `framing`. */
export type Framing = { insetLeft: number; unlessShown?: boolean; settlementRings?: number };

/** Landfall's close-up, reduced when necessary to fit the whole ring above the inspector. */
export function settlementZoom(width: number, height: number, hexWidth: number, hexHeight: number, rings: number) {
  return Math.min(
    2.2,
    Math.max(1, (width - 96) / (hexWidth * (1 + 2 * rings))),
    Math.max(1, (height - 200) / (hexHeight * (1 + 1.5 * rings))),
  );
}

/**
 * How far the camera has to go, in the world's own units, for `target` to be in the middle of what a panel leaves of
 * the view: the nearest way, the map repeating east-west every `period`. `around` is how far the tiles to show with it
 * reach on either side.
 *
 * With `unlessShown`, `null` when they are in sight already, and only as far east or west as it takes when they are
 * under the panel. A target out of sight is brought to the middle all the same.
 */
export const cameraMove = (
  target: Point,
  view: CameraView,
  { insetLeft, unlessShown = false, settlementRings }: Framing,
  { period, around }: { period: number; around: number },
): Point | null => {
  const { left, top, width, height, scale } = view;
  const middle = {
    x: left + (width + insetLeft) / (2 * scale),
    y: top + (height - (settlementRings ? 120 : 0)) / (2 * scale),
  };
  const east = target.x - middle.x;
  const by = { x: east - period * Math.round(east / period), y: target.y - middle.y };
  // where it is on the screen as things are
  const at = { x: (middle.x + by.x - left) * scale, y: (target.y - top) * scale };
  if (!unlessShown || at.x > width || at.y < 0 || at.y > height) {
    return by;
  }
  // how far the western edge of the tiles is into the panel
  const hidden = insetLeft - (at.x - around * scale);
  // brought out from under it, and no further than the middle
  return hidden <= 0 ? null : { x: Math.max(-(hidden + MARGIN) / scale, by.x), y: 0 };
};

/** Between a hex and the card beside it, and at least between the card and the edges of the view, in CSS pixels. */
const CARD_GAP = 10;

/**
 * Where a card goes beside a hex, in CSS pixels from the top left of the view: on the side asked for, on the other
 * when that one has no room for it, and as high as the hex, give or take what keeps it in sight. `reach` is how far
 * the hex goes on either side of its middle.
 */
export const besideHex = (
  hex: Point & { reach: number },
  card: { width: number; height: number },
  view: { width: number; height: number },
  side: "west" | "east",
): Point => {
  const west = hex.x - hex.reach - CARD_GAP - card.width;
  const east = hex.x + hex.reach + CARD_GAP;
  const fits = { west: west >= CARD_GAP, east: east + card.width <= view.width - CARD_GAP };
  const other = side === "west" ? "east" : "west";
  const taken = !fits[side] && fits[other] ? other : side;
  const within = (at: number, size: number, room: number) => Math.max(Math.min(at, room - size - CARD_GAP), CARD_GAP);
  return {
    x: within(taken === "west" ? west : east, card.width, view.width),
    y: within(hex.y - card.height / 2, card.height, view.height),
  };
};
