import { CanvasSource, Texture } from "pixi.js";

import { drawFrame } from "./spriteCanvas";

/** How much of its light a greyed drawing keeps: a grey one as bright as the others would only look pale. */
const LIGHT = 0.75;

/** A colour without its hue, as bright as the greyed drawing it goes with: for the marks, which are tinted. */
export const greyTint = (color: number): number => {
  const [red, green, blue] = [(color >> 16) & 0xff, (color >> 8) & 0xff, color & 0xff];
  const grey = Math.round((0.3 * red + 0.59 * green + 0.11 * blue) * LIGHT);
  return (grey << 16) | (grey << 8) | grey;
};

/** The copies made so far: a building switched off and on again takes the same one. */
const greys = new WeakMap<Texture, Texture>();

/**
 * A sprite sheet's frame without its colours, for what stands without working.
 *
 * A copy made once rather than a filter on the sprite: a filter would draw each of them apart, every frame,
 * and break the batch the others are drawn in.
 */
export const greyTexture = (texture: Texture): Texture => {
  const made = greys.get(texture);
  if (made) {
    return made;
  }
  const { resolution } = texture.source;
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(texture.orig.width * resolution);
  canvas.height = Math.round(texture.orig.height * resolution);
  const { width, height } = canvas;
  const context = canvas.getContext("2d")!;
  drawFrame(context, texture, width, height);
  // a grey of the drawing's own lights, then darker: both spill around it, until it is cut out again
  context.globalCompositeOperation = "saturation";
  context.fillStyle = "#808080";
  context.fillRect(0, 0, width, height);
  context.globalCompositeOperation = "multiply";
  context.fillStyle = `rgb(${Array(3)
    .fill(Math.round(255 * LIGHT))
    .join(" ")})`;
  context.fillRect(0, 0, width, height);
  context.globalCompositeOperation = "destination-in";
  drawFrame(context, texture, width, height);

  // drawn much smaller than it is when zoomed out, like the frame it comes from: see `initializeAssets`
  const source = new CanvasSource({ resource: canvas, resolution, autoGenerateMipmaps: true });
  const grey = new Texture({ source });
  greys.set(texture, grey);
  return grey;
};
