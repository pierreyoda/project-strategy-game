import type { Point } from "../../map/hexLayout";

/** Room left between a panel and what it hid, in CSS pixels. */
const MARGIN = 24;

/** What the camera shows: from where in the world, how large on the screen, and at which zoom. */
export type CameraView = { left: number; top: number; width: number; height: number; scale: number };

/** How a tile is brought into view: see `GameView`'s `framing`. */
export type Framing = { insetLeft: number; unlessShown?: boolean };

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
  { insetLeft, unlessShown = false }: Framing,
  { period, around }: { period: number; around: number },
): Point | null => {
  const { left, top, width, height, scale } = view;
  const middle = { x: left + (width + insetLeft) / (2 * scale), y: top + height / (2 * scale) };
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
