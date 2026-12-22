/**
 * What rises from the buildings of the map - smoke, steam, flames - as plain data, and the maths moving it.
 *
 * Nothing here knows of Pixi, of a building or of a map: `emissions.ts` says what a building gives off and
 * where, `particleField.ts` draws it. Lengths are in the sprites' own frame (`SPRITE_FRAME`), so that an
 * effect is drawn at the scale of the art it rises from; times are in seconds.
 */

/** The shapes particles are drawn with, white for their tint to colour: see `particleShapes.ts`. */
export const PARTICLE_SHAPES = ["haze", "puff", "tongue"] as const;
export type ParticleShape = (typeof PARTICLE_SHAPES)[number];

type Size = { width: number; height: number };

/**
 * One kind of particle of an effect. There are always `count` of them, evenly spread over one `life` and
 * starting over at the end of it: a particle is never added nor removed, which is what lets the renderer
 * keep its shape on the GPU rather than send it again every frame.
 */
export type ParticleLayer = {
  shape: ParticleShape;
  count: number;
  /** How long a particle lasts, from birth to death. */
  life: number;
  /** How far up and right it ends from where it started, bending with the wind on the way. */
  rise: number;
  drift: number;
  /** How far from the emitter it may start, and how far it wanders on its way. */
  jitter: number;
  sway: number;
  /** Its size at birth and at death. */
  from: Size;
  to: Size;
  /** Its opacity at the fullest, and the shares of its life it fades in and out over. */
  alpha: number;
  fade: { in: number; out: number };
  /** Its colours over its life. */
  tint: readonly number[];
};

const square = (side: number): Size => ({ width: side, height: side });

/**
 * The effects, each one its layers from back to front.
 *
 * Smoke and steam are rounded puffs with a feathered rim over a faint haze, which ties them together into
 * one plume. Adding an effect is adding an entry here; only a new silhouette needs a new shape.
 */
export const PARTICLE_EFFECTS = {
  smoke: [
    {
      shape: "haze",
      count: 6,
      life: 5.6,
      rise: 275,
      drift: 300,
      jitter: 4,
      sway: 14,
      from: { width: 70, height: 56 },
      to: { width: 290, height: 200 },
      alpha: 0.42,
      fade: { in: 0.08, out: 0.75 },
      // darker at the chimney's mouth
      tint: [0x7c8790, 0xb4bec5, 0xd4dce1],
    },
    {
      shape: "puff",
      count: 9,
      life: 5.6,
      rise: 275,
      drift: 300,
      jitter: 4,
      sway: 14,
      from: { width: 54, height: 38 },
      to: { width: 214, height: 136 },
      alpha: 0.6,
      fade: { in: 0.07, out: 0.8 },
      tint: [0x828e97, 0xb9c3ca, 0xdde4e8],
    },
  ],
  steam: [
    {
      shape: "haze",
      count: 6,
      life: 6.2,
      rise: 222,
      drift: 252,
      jitter: 6,
      sway: 14,
      from: { width: 100, height: 72 },
      to: { width: 270, height: 186 },
      alpha: 0.45,
      fade: { in: 0.1, out: 0.75 },
      tint: [0xffffff],
    },
    {
      shape: "puff",
      count: 9,
      life: 6.2,
      rise: 222,
      drift: 252,
      jitter: 6,
      sway: 14,
      from: { width: 80, height: 50 },
      to: { width: 200, height: 126 },
      alpha: 0.64,
      fade: { in: 0.1, out: 0.8 },
      tint: [0xffffff],
    },
  ],
  flame: [
    // its glow, then the tongues, then the brighter ones at its heart
    {
      shape: "haze",
      count: 2,
      life: 1.1,
      rise: 6,
      drift: 2,
      jitter: 3,
      sway: 2,
      from: square(120),
      to: square(150),
      alpha: 0.3,
      fade: { in: 0.5, out: 0.5 },
      tint: [0xff9d4d],
    },
    {
      shape: "tongue",
      count: 6,
      life: 0.72,
      rise: 54,
      drift: 12,
      jitter: 5,
      sway: 7,
      from: { width: 36, height: 50 },
      to: { width: 9, height: 26 },
      alpha: 0.95,
      fade: { in: 0.12, out: 0.3 },
      tint: [0xffb056, 0xff8f3a, 0xf0642c],
    },
    {
      shape: "tongue",
      count: 4,
      life: 0.5,
      rise: 28,
      drift: 5,
      jitter: 3,
      sway: 3,
      from: { width: 20, height: 32 },
      to: { width: 6, height: 14 },
      alpha: 0.95,
      fade: { in: 0.1, out: 0.4 },
      tint: [0xfff0cf, 0xffd98f],
    },
  ],
} as const satisfies Record<string, readonly ParticleLayer[]>;

export type ParticleEffect = keyof typeof PARTICLE_EFFECTS;

/** The layers of an effect. */
export const layersOf = (effect: ParticleEffect): readonly ParticleLayer[] => PARTICLE_EFFECTS[effect];

/** An effect going off somewhere. */
export type ParticleEmitter = {
  effect: ParticleEffect;
  x: number;
  y: number;
  /** Size of the effect: how long one of its own units is, in those of `x` and `y`. */
  scale: number;
  /** Sets it apart from the others, which would all puff in step. The same seed always gives the same plume. */
  seed: number;
};

/** A particle at some point of its life: its centre and size, in the units of its emitter's position. */
export type ParticleSample = { x: number; y: number; width: number; height: number; alpha: number; tint: number };

export const createParticleSample = (): ParticleSample => ({ x: 0, y: 0, width: 0, height: 0, alpha: 0, tint: 0 });

/** How far a particle's rise and drift may stray from its layer's, and its size, as shares of them. */
const RISE_VARIANCE = 0.12;
const DRIFT_VARIANCE = 0.15;
const SIZE_VARIANCE = 0.14;

/** Pseudo-random number in [0, 1), always the same for the given particle and salt (hashed with "lowbias32"). */
const particleRandom = (seed: number, index: number, salt: number): number => {
  let hash = Math.imul(seed, 0x27d4eb2d) ^ Math.imul(index + 1, 0x165667b1) ^ Math.imul(salt, 0x9e3779b1);
  hash = Math.imul(hash ^ (hash >>> 16), 0x7feb352d);
  hash = Math.imul(hash ^ (hash >>> 15), 0x846ca68b);
  return ((hash ^ (hash >>> 16)) >>> 0) / 2 ** 32;
};

/** The given random number as a factor around 1, `variance` away from it at most. */
const around = (variance: number, random: number) => 1 + variance * (2 * random - 1);

const mix = (from: number, to: number, share: number) => from + (to - from) * share;

const mixTint = (from: number, to: number, share: number): number => {
  const channel = (shift: number) => Math.round(mix((from >> shift) & 0xff, (to >> shift) & 0xff, share)) << shift;
  return channel(16) | channel(8) | channel(0);
};

const tintAt = (tints: readonly number[], share: number): number => {
  if (tints.length === 1) {
    return tints[0];
  }
  const position = share * (tints.length - 1);
  const index = Math.min(Math.floor(position), tints.length - 2);
  return mixTint(tints[index], tints[index + 1], position - index);
};

/**
 * Where the `index`th particle of a layer is at the given time, written to `out`: this runs for every
 * particle of every frame, which is no place to allocate.
 *
 * It is worked out from the clock alone rather than moved a step at a time. A plume is whole from the
 * first frame it shows, costs nothing while it does not, and carries on where it was when what draws it
 * is rebuilt - which the map does every time its world changes.
 */
export const sampleParticle = (
  layer: ParticleLayer,
  { x, y, scale, seed }: ParticleEmitter,
  index: number,
  time: number,
  out: ParticleSample,
): void => {
  const lives = time / layer.life + index / layer.count + particleRandom(seed, 0, 0);
  const life = Math.floor(lives);
  const age = lives - life;
  // another path every life, but always the same size: a layer of a constant one is sent to the GPU once
  const start = particleRandom(seed, index, 3 * life + 1);
  const bend = particleRandom(seed, index, 3 * life + 2);
  const reach = particleRandom(seed, index, 3 * life + 3);
  const size = around(SIZE_VARIANCE, particleRandom(seed, index, -1));

  // quick at first, slowing down as it spreads, while the wind takes it further and further
  const left = 1 - age;
  const risen = 1 - left * left * (0.6 + 0.4 * left);
  const blown = age * Math.sqrt(age);
  const grown = 1 - left * left;
  const wander = layer.sway * Math.sin(2 * Math.PI * (bend + age)) * age;
  out.x = x + scale * (layer.jitter * (2 * start - 1) + layer.drift * blown * around(DRIFT_VARIANCE, reach) + wander);
  out.y = y - scale * layer.rise * risen * around(RISE_VARIANCE, bend);
  out.width = scale * size * mix(layer.from.width, layer.to.width, grown);
  out.height = scale * size * mix(layer.from.height, layer.to.height, grown);

  const { fade } = layer;
  out.alpha = layer.alpha * Math.min(fade.in > 0 ? age / fade.in : 1, fade.out > 0 ? left / fade.out : 1, 1);
  out.tint = tintAt(layer.tint, age);
};

/** How far from its emitter an effect ever draws, at a scale of 1: what tells whether any of it is in view. */
export const effectReach = (effect: ParticleEffect): number =>
  Math.max(
    ...layersOf(effect).map(({ rise, drift, jitter, sway, from, to }) => {
      const travel = Math.max(rise * (1 + RISE_VARIANCE), Math.abs(drift) * (1 + DRIFT_VARIANCE) + jitter + sway);
      const size = Math.max(from.width, from.height, to.width, to.height) * (1 + SIZE_VARIANCE);
      return travel + size / 2;
    }),
  );

/** The properties of a particle that Pixi's `ParticleContainer` sends to the GPU, each every frame or on demand. */
export type ParticleProperties = Record<"position" | "vertex" | "color" | "uvs" | "rotation", boolean>;

/**
 * Which properties the given layers change from one frame to the next, the only ones worth sending to the
 * GPU at every one of them. The others are sent when the particles are laid out: see `particleField.ts`.
 */
export const dynamicPropertiesOf = (layers: readonly ParticleLayer[]): ParticleProperties => ({
  position: layers.some(({ rise, drift, jitter, sway }) => [rise, drift, jitter, sway].some((length) => length !== 0)),
  // its size, which Pixi applies to the corners of its quad
  vertex: layers.some(({ from, to }) => from.width !== to.width || from.height !== to.height),
  // its tint and its opacity, packed together
  color: layers.some(({ fade, tint }) => fade.in > 0 || fade.out > 0 || tint.length > 1),
  // a particle keeps the shape of its layer, upright: neither ever changes
  uvs: false,
  rotation: false,
});
