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
  // a glint's: four rays running thin, brightest where they meet
  star: (context) => {
    const tip = SHAPE_SIZE / 2;
    context.save();
    context.beginPath();
    context.moveTo(0, -tip);
    context.bezierCurveTo(1, -3, 3, -1, tip, 0);
    context.bezierCurveTo(3, 1, 1, 3, 0, tip);
    context.bezierCurveTo(-1, 3, -3, 1, -tip, 0);
    context.bezierCurveTo(-3, -1, -1, -3, 0, -tip);
    context.clip();
    disc(context, [
      [0, 1],
      [0.45, 0.95],
      [1, 0.3],
    ]);
    context.restore();
    disc(context, [
      [0, 0.95],
      [0.12, 0.5],
      [0.3, 0.12],
      [0.5, 0],
    ]);
  },
  // the near side of a ring on the ground: its far side is behind what stands in the middle of it
  ripple: (context) => {
    disc(context, [
      [0, 0],
      [0.74, 0],
      [0.88, 1],
      [1, 0],
    ]);
    const nearness = context.createLinearGradient(0, -SHAPE_SIZE / 2, 0, SHAPE_SIZE / 2);
    nearness.addColorStop(0.3, "rgb(0 0 0 / 0)");
    nearness.addColorStop(0.6, "rgb(0 0 0 / 1)");
    context.globalCompositeOperation = "destination-in";
    context.fillStyle = nearness;
    context.fillRect(-CELL / 2, -CELL / 2, CELL, CELL);
  },
  // a thin skin, and the light on it
  bubble: (context) => {
    disc(context, [
      [0, 0.06],
      [0.66, 0.1],
      [0.88, 0.95],
      [1, 0],
    ]);
    context.beginPath();
    context.ellipse(-20, -22, 13, 8, -Math.PI / 4, 0, 2 * Math.PI);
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
    context.save();
    context.beginPath();
    context.rect(index * CELL, 0, CELL, CELL);
    // to its own cell, whatever a drawing does with what is already there
    context.clip();
    context.translate((index + 0.5) * CELL, CELL / 2);
    DRAWINGS[shape](context);
    context.restore();
  });

  // drawn a lot smaller than they are at most zooms, where they would shimmer without mipmaps
  const source = new CanvasSource({ resource: canvas, autoGenerateMipmaps: true });
  const frame = (shape: ParticleShape) =>
    new Texture({ source, frame: new Rectangle(PARTICLE_SHAPES.indexOf(shape) * CELL, 0, CELL, CELL) });
  return {
    sheet: new Texture({ source }),
    frames: Object.fromEntries<Texture>(
      PARTICLE_SHAPES.map((shape) => [shape, frame(shape)]),
    ) as ParticleShapes["frames"],
  };
};

export const destroyParticleShapes = ({ sheet, frames }: ParticleShapes): void => {
  for (const frame of Object.values(frames)) {
    frame.destroy();
  }
  sheet.destroy(true);
};
