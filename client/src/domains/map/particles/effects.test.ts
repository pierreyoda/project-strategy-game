import { describe, expect, it } from "vitest";

import {
  PARTICLE_EFFECTS,
  type ParticleEffect,
  type ParticleEmitter,
  type ParticleLayer,
  type ParticleSample,
  createParticleSample,
  dynamicPropertiesOf,
  effectReach,
  layersOf,
  sampleParticle,
} from "./effects";

const EFFECTS = Object.keys(PARTICLE_EFFECTS) as ParticleEffect[];

const emitter = (effect: ParticleEffect, seed = 1): ParticleEmitter => ({ effect, x: 100, y: 50, scale: 0.5, seed });

const sampled = (layer: ParticleLayer, from: ParticleEmitter, index: number, time: number): ParticleSample => {
  const sample = createParticleSample();
  sampleParticle(layer, from, index, time, sample);
  return sample;
};

/** Every particle of an effect, over a minute of its life. */
const samplesOf = (from: ParticleEmitter): ParticleSample[] =>
  layersOf(from.effect).flatMap((layer) =>
    Array.from({ length: 600 }, (_, step) => step / 10).flatMap((time) =>
      Array.from({ length: layer.count }, (_, index) => sampled(layer, from, index, time)),
    ),
  );

describe("a particle", () => {
  it("is where the clock says it is, however often it is asked", () => {
    const [layer] = layersOf("smoke");
    const first = sampled(layer, emitter("smoke"), 3, 12.34);
    sampled(layer, emitter("smoke"), 3, 99);
    expect(sampled(layer, emitter("smoke"), 3, 12.34)).toStrictEqual(first);
  });

  it("is invisible as it starts over, so that it is never seen jumping back", () => {
    for (const layer of EFFECTS.flatMap(layersOf)) {
      const samples = Array.from({ length: 4000 }, (_, step) => sampled(layer, emitter("smoke"), 0, step / 1000));
      samples.slice(1).forEach(({ x, y, alpha }, index) => {
        const before = samples[index];
        if (Math.hypot(x - before.x, y - before.y) > 2) {
          expect(Math.max(alpha, before.alpha)).toBeLessThan(0.05);
        }
      });
    }
  });

  it("rises, spreads and stays within its effect's reach", () => {
    for (const effect of EFFECTS) {
      const from = emitter(effect);
      const reach = effectReach(effect) * from.scale;
      for (const { x, y, width, height, alpha } of samplesOf(from)) {
        expect(Math.abs(x - from.x) + width / 2).toBeLessThanOrEqual(reach);
        expect(Math.abs(y - from.y) + height / 2).toBeLessThanOrEqual(reach);
        expect(y).toBeLessThanOrEqual(from.y);
        expect(alpha).toBeGreaterThanOrEqual(0);
        expect(alpha).toBeLessThanOrEqual(1);
      }
    }
  });

  it("does not move in step with those of another emitter", () => {
    const [layer] = layersOf("smoke");
    expect(sampled(layer, emitter("smoke", 1), 0, 5)).not.toStrictEqual(sampled(layer, emitter("smoke", 2), 0, 5));
  });
});

describe("the properties sent to the GPU at every frame", () => {
  /** A layer that changes nothing of its particles. */
  const still: ParticleLayer = {
    shape: "haze",
    count: 4,
    life: 1,
    rise: 0,
    drift: 0,
    jitter: 0,
    sway: 0,
    from: { width: 10, height: 10 },
    to: { width: 10, height: 10 },
    alpha: 1,
    fade: { in: 0, out: 0 },
    tint: [0xffffff],
  };

  it("are those the effects change: never the shape nor the rotation", () => {
    expect(dynamicPropertiesOf(Object.values(PARTICLE_EFFECTS).flat())).toStrictEqual({
      position: true,
      vertex: true,
      color: true,
      uvs: false,
      rotation: false,
    });
  });

  it("are only those a layer has a reason to change", () => {
    const changed = (changes: Partial<ParticleLayer>) =>
      Object.entries(dynamicPropertiesOf([still, { ...still, ...changes }]))
        .filter(([, dynamic]) => dynamic)
        .map(([property]) => property);
    expect(changed({})).toStrictEqual([]);
    expect(changed({ rise: 10 })).toStrictEqual(["position"]);
    expect(changed({ to: { width: 10, height: 20 } })).toStrictEqual(["vertex"]);
    expect(changed({ fade: { in: 0, out: 0.5 } })).toStrictEqual(["color"]);
    expect(changed({ tint: [0xffffff, 0] })).toStrictEqual(["color"]);
  });

  it("can leave out a constant size, a particle's own being the same all its life", () => {
    const sizes = Array.from({ length: 50 }, (_, step) => sampled(still, emitter("smoke"), 2, step / 7).width);
    expect(new Set(sizes).size).toBe(1);
  });
});
