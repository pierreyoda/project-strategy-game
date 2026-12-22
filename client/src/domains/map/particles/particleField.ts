import { Particle, ParticleContainer } from "pixi.js";

import {
  PARTICLE_EFFECTS,
  type ParticleEffect,
  type ParticleEmitter,
  createParticleSample,
  dynamicPropertiesOf,
  effectReach,
  layersOf,
  sampleParticle,
} from "./effects";
import { type ParticleShapes, SHAPE_SIZE } from "./particleShapes";

/**
 * Heights of a hex on screen, in pixels, over which the particles fade in: past the sprites they rise
 * from, since a plume is a few pixels of noise while a building is one of many. A new game opens at 64.
 */
const PARTICLES_FADE_IN = { from: 40, to: 64 };

/** The opacity of the particles while a hex is that tall on screen: at 0, there are none to draw. */
export const particlesOpacity = (hexHeight: number): number =>
  Math.min(Math.max((hexHeight - PARTICLES_FADE_IN.from) / (PARTICLES_FADE_IN.to - PARTICLES_FADE_IN.from), 0), 1);

/** What the camera shows of the map, in its coordinates. */
export type ParticleViewport = { left: number; right: number; top: number; bottom: number };

export type ParticleField = {
  /** What to add to the scene. */
  view: ParticleContainer;
  /**
   * Replace the emitters. They are drawn twice, `period` apart, for the map to wrap around east-west: see
   * `wrapBounds`.
   */
  setEmitters: (emitters: readonly ParticleEmitter[], period: number) => void;
  /** Draw the particles as they are at `time`, in seconds, those in the viewport only. */
  draw: (time: number, viewport: ParticleViewport, opacity: number) => void;
};

const REACH = Object.fromEntries(
  Object.keys(PARTICLE_EFFECTS).map((effect) => [effect, effectReach(effect as ParticleEffect)]),
) as Record<ParticleEffect, number>;

/** A particle's colour as Pixi packs it: its opacity, then its tint from blue to red. */
const packColor = (tint: number, alpha: number): number =>
  ((Math.round(alpha * 0xff) << 24) | ((tint & 0xff) << 16) | (tint & 0xff00) | (tint >> 16)) >>> 0;

/**
 * Every particle of a map, in one `ParticleContainer`: one texture and one draw call, however many
 * buildings are at work.
 *
 * Pixi sends the properties of the particles to the GPU in two buffers: the dynamic ones at every frame,
 * the static ones only once `update()` is called. The work is split the same way. Laying the particles
 * out - which there are, and the shape of each - happens when an emitter comes into view or leaves it;
 * in between, animating them only touches what `dynamicPropertiesOf` finds the effects to change.
 */
export const createParticleField = ({ sheet, frames }: ParticleShapes): ParticleField => {
  const view = new ParticleContainer({
    label: "map-particles",
    texture: sheet,
    dynamicProperties: dynamicPropertiesOf(Object.values(PARTICLE_EFFECTS).flat()),
  });
  /** Every particle there ever was, for the ones going out of view to serve again. */
  const pool: Particle[] = [];
  const sample = createParticleSample();

  let emitters: readonly ParticleEmitter[] = [];
  let period = 0;
  /**
   * The copies of the emitters in view: the first one of the `index`th emitter is `2 * index`, the one a
   * period further east `2 * index + 1`. `laidOut` are those the particles are laid out for, in order.
   */
  let inView: number[] = [];
  let laidOut: number[] = [];
  let stale = false;

  const offsetOf = (copy: number) => (copy % 2) * period;
  const emitterOf = (copy: number) => emitters[copy >> 1];

  const findInView = ({ left, right, top, bottom }: ParticleViewport) => {
    inView.length = 0;
    for (let copy = 0; copy < 2 * emitters.length; copy++) {
      const { effect, x, y, scale } = emitterOf(copy);
      const reach = REACH[effect] * scale;
      const copyX = x + offsetOf(copy);
      if (copyX + reach > left && copyX - reach < right && y + reach > top && y - reach < bottom) {
        inView.push(copy);
      }
    }
  };

  /** Give each layer of each emitter in view its run of particles, with what they keep for as long as they have it. */
  const layOut = () => {
    const particles = view.particleChildren;
    let next = 0;
    for (const copy of inView) {
      for (const { shape, count } of layersOf(emitterOf(copy).effect)) {
        for (let index = 0; index < count; index++, next++) {
          const texture = frames[shape];
          const particle = (pool[next] ??= new Particle({ texture, anchorX: 0.5, anchorY: 0.5 }));
          particle.texture = texture;
          particles[next] = particle;
        }
      }
    }
    particles.length = next;
    // the static properties are sent again: a longer list would otherwise be drawn past the end of their buffer
    view.update();
    [laidOut, inView] = [inView, laidOut];
    stale = false;
  };

  const animate = (time: number) => {
    const particles = view.particleChildren;
    let next = 0;
    for (const copy of laidOut) {
      const emitter = emitterOf(copy);
      const offset = offsetOf(copy);
      for (const layer of layersOf(emitter.effect)) {
        for (let index = 0; index < layer.count; index++, next++) {
          sampleParticle(layer, emitter, index, time, sample);
          const particle = particles[next];
          particle.x = sample.x + offset;
          particle.y = sample.y;
          particle.scaleX = sample.width / SHAPE_SIZE;
          particle.scaleY = sample.height / SHAPE_SIZE;
          particle.color = packColor(sample.tint, sample.alpha);
        }
      }
    }
  };

  return {
    view,
    setEmitters: (newEmitters, newPeriod) => {
      emitters = newEmitters;
      period = newPeriod;
      stale = true;
    },
    draw: (time, viewport, opacity) => {
      view.visible = opacity > 0;
      view.alpha = opacity;
      if (opacity === 0) {
        return;
      }
      findInView(viewport);
      if (stale || inView.length !== laidOut.length || inView.some((copy, index) => copy !== laidOut[index])) {
        layOut();
      }
      animate(time);
    },
  };
};
