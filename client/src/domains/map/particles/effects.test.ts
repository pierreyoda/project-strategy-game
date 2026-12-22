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
      samples.slice(1).forEach(({ x, y, width, alpha }, index) => {
        const before = samples[index];
        // one that is not out is nowhere, and comes out where it likes: a bubble bursts at once
        const out = width > 0 && before.width > 0;
        if (out && Math.hypot(x - before.x, y - before.y) > 2) {
          expect(Math.max(alpha, before.alpha)).toBeLessThan(0.05);
        }
      });
    }
  });

  it("rises, spreads and stays within its effect's reach", () => {
    for (const effect of EFFECTS) {
      const from = emitter(effect);
      const reach = effectReach(effect) * from.scale;
      // from anywhere in the ellipse it starts in, and never under it
      const lowest = Math.max(...layersOf(effect).map(({ spread }) => spread.height / 2));
      // the furthest of them all, rather than an assertion for each of these many
      const furthest = { x: 0, y: 0, down: -Infinity };
      const alphas = { least: Infinity, most: -Infinity };
      for (const { x, y, width, height, alpha } of samplesOf(from)) {
        furthest.x = Math.max(furthest.x, Math.abs(x - from.x) + width / 2);
        furthest.y = Math.max(furthest.y, Math.abs(y - from.y) + height / 2);
        furthest.down = Math.max(furthest.down, y - from.y);
        alphas.least = Math.min(alphas.least, alpha);
        alphas.most = Math.max(alphas.most, alpha);
      }
      expect(furthest.x).toBeLessThanOrEqual(reach);
      expect(furthest.y).toBeLessThanOrEqual(reach);
      expect(furthest.down).toBeLessThanOrEqual(lowest * from.scale + 1e-9);
      expect(alphas.least).toBeGreaterThanOrEqual(0);
      expect(alphas.most).toBeLessThanOrEqual(1);
    }
  });

  it("does not move in step with those of another emitter", () => {
    const [layer] = layersOf("smoke");
    expect(sampled(layer, emitter("smoke", 1), 0, 5)).not.toStrictEqual(sampled(layer, emitter("smoke", 2), 0, 5));
  });
});

/** A layer that changes nothing of its particles. */
const still: ParticleLayer = {
  shape: "haze",
  count: 4,
  life: 1,
  rise: 0,
  drift: 0,
  spread: { width: 0, height: 0 },
  sway: 0,
  from: { width: 10, height: 10 },
  to: { width: 10, height: 10 },
  alpha: 1,
  fade: { in: 0, out: 0 },
  tint: [0xffffff],
};

describe("a layer", () => {
  const at = (changes: Partial<ParticleLayer>, steps = 1000) =>
    Array.from({ length: steps }, (_, step) => sampled({ ...still, ...changes }, emitter("smoke"), 0, step / steps));

  it("shows its particles for their span only, the rest of their life going by unseen", () => {
    const shown = at({ span: { from: 0.2, to: 0.5 } }).filter(({ alpha }) => alpha > 0);
    expect(shown.length / 1000).toBeCloseTo(0.3);
    expect(shown.every(({ width }) => width > 0)).toBe(true);
  });

  it("swells to its full size halfway through and back", () => {
    // from the birth of a particle: the seed starts it somewhere in its life
    const widths = at({ swell: true, to: { width: 90, height: 90 } }).map(({ width }) => width);
    const [smallest, largest] = [Math.min(...widths), Math.max(...widths)];
    expect(largest / smallest).toBeCloseTo(9, 0);
    const half = (widths.indexOf(largest) - widths.indexOf(smallest) + 1000) % 1000;
    expect(Math.abs(half - 500)).toBeLessThan(2);
  });

  it("hops off its rim, away from the middle, and lands at the height it left", () => {
    const hop = { path: "hop", rise: 100, drift: 80, spread: { width: 200, height: 40 } } as const;
    const from = emitter("smoke");
    const samples = Array.from({ length: 8000 }, (_, step) => sampled({ ...still, ...hop }, from, 0, step / 200));
    // the ends of its arc are the nearest to the middle it leaves from
    expect(Math.min(...samples.map(({ x }) => Math.abs(x - from.x)))).toBeGreaterThan(0.45 * 100 * from.scale);
    expect(Math.max(...samples.map(({ y }) => y))).toBeLessThanOrEqual(from.y + 20 * from.scale);
    const sides = samples.map(({ x }) => Math.sign(x - from.x));
    expect(new Set(sides)).toStrictEqual(new Set([-1, 1]));
  });
});

describe("the properties sent to the GPU at every frame", () => {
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
    expect(changed({ spread: { width: 0, height: 10 } })).toStrictEqual(["position"]);
    expect(changed({ span: { from: 0, to: 0.5 } })).toStrictEqual(["vertex", "color"]);
    expect(changed({ to: { width: 10, height: 20 } })).toStrictEqual(["vertex"]);
    expect(changed({ fade: { in: 0, out: 0.5 } })).toStrictEqual(["color"]);
    expect(changed({ tint: [0xffffff, 0] })).toStrictEqual(["color"]);
  });

  it("can leave out a constant size, a particle's own being the same all its life", () => {
    const sizes = Array.from({ length: 50 }, (_, step) => sampled(still, emitter("smoke"), 2, step / 7).width);
    expect(new Set(sizes).size).toBe(1);
  });
});
