import { CanvasSource, Rectangle, Texture } from "pixi.js";

import { PARTICLE_SHAPES, type ParticleShape } from "./effects";

/** The shapes of the particles, as frames of one texture: a `ParticleContainer` draws from a single one. */
export type ParticleShapes = { sheet: Texture; frames: Record<ParticleShape, Texture> };

/** Side of a shape's cell in the sheet, and of the shape within it: the margin keeps neighbours from bleeding in. */
const CELL = 128;
export const SHAPE_SIZE = 116;

/** A disc fading out towards its rim: opacities by share of its radius. */
const disc = (context: CanvasRenderingContext2D, stops: readonly [radius: number, alpha: number][]) => {
  const gradient = context.createRadialGradient(0, 0, 0, 0, 0, SHAPE_SIZE / 2);
  for (const [radius, alpha] of stops) {
    gradient.addColorStop(radius, `rgb(255 255 255 / ${alpha})`);
  }
  context.fillStyle = gradient;
  context.fillRect(-CELL / 2, -CELL / 2, CELL, CELL);
};

/** How each shape is drawn, in white and around the origin. */
const DRAWINGS: Record<ParticleShape, (context: CanvasRenderingContext2D) => void> = {
  // nothing but a falloff
  haze: (context) =>
    disc(context, [
      [0, 0.95],
      [0.35, 0.62],
      [0.7, 0.18],
      [1, 0],
    ]),
  // full nearly to its rim, which is feathered
  puff: (context) =>
    disc(context, [
      [0, 1],
      [0.62, 0.96],
      [0.8, 0.6],
      [1, 0],
    ]),
  // a flame's: a round foot drawn up into a point, leaning a little
  tongue: (context) => {
    context.beginPath();
    context.moveTo(0, -58);
    context.bezierCurveTo(12, -22, 44, -6, 40, 26);
    context.bezierCurveTo(36, 62, -36, 62, -40, 26);
    context.bezierCurveTo(-44, -2, -10, -16, 0, -58);
    context.fillStyle = "#fff";
    context.fill();
  },
};

/** Draw the shapes. Generated rather than shipped, like the ground's noise: a few gradients, tinted when drawn. */
export const createParticleShapes = (): ParticleShapes => {
  const canvas = document.createElement("canvas");
  canvas.width = PARTICLE_SHAPES.length * CELL;
  canvas.height = CELL;
  const context = canvas.getContext("2d");
  if (!context) {
    throw new Error("the particles' shapes need a 2D canvas context.");
  }
  PARTICLE_SHAPES.forEach((shape, index) => {
    context.setTransform(1, 0, 0, 1, (index + 0.5) * CELL, CELL / 2);
    DRAWINGS[shape](context);
  });

  // drawn a lot smaller than they are at most zooms, where they would shimmer without mipmaps
  const source = new CanvasSource({ resource: canvas, autoGenerateMipmaps: true });
  const frame = (shape: ParticleShape) =>
    new Texture({ source, frame: new Rectangle(PARTICLE_SHAPES.indexOf(shape) * CELL, 0, CELL, CELL) });
  return {
    sheet: new Texture({ source }),
    frames: { haze: frame("haze"), puff: frame("puff"), tongue: frame("tongue") },
  };
};

export const destroyParticleShapes = ({ sheet, frames }: ParticleShapes): void => {
  for (const frame of Object.values(frames)) {
    frame.destroy();
  }
  sheet.destroy(true);
};
