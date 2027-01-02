/**
 * What moves on the map - the smoke and flames of its buildings, the glints and ripples of its deposits - as
 * plain data, and the maths moving it.
 *
 * Nothing here knows of Pixi, of a building or of a map: `emissions.ts` says what gives off what and where,
 * `particleField.ts` draws it. Lengths are in the sprites' own frame (`SPRITE_FRAME`), so that an
 * effect is drawn at the scale of the art it rises from; times are in seconds.
 */

/** The shapes particles are drawn with, white for their tint to colour: see `particleShapes.ts`. */
export const PARTICLE_SHAPES = ["haze", "puff", "tongue", "star", "ripple", "bubble"] as const;
export type ParticleShape = (typeof PARTICLE_SHAPES)[number];

type Size = { width: number; height: number };

/**
 * How particles travel: a `plume` rises and slows down, bending with the wind; a `hop` is thrown up to
 * either side and falls back to where it left.
 */
export type ParticlePath = "plume" | "hop";

/**
 * One kind of particle of an effect. There are always `count` of them, evenly spread over one `life` and
 * starting over at the end of it: a particle is never added nor removed, which is what lets the renderer
 * keep its shape on the GPU rather than send it again every frame.
 */
export type ParticleLayer = {
  shape: ParticleShape;
  /** Adds its colour to what is under it rather than covering it: a glint, a glow. Over all that does not. */
  light?: boolean;
  count: number;
  /** How long a particle lasts, from birth to death. */
  life: number;
  /**
   * The share of that life it is out for, all of it unless told otherwise. What follows happens within it,
   * and nothing shows of the particle for the rest: a glint that comes and goes, a bubble that bursts.
   */
  span?: { from: number; to: number };
  /** A plume's unless told otherwise. */
  path?: ParticlePath;
  /** How far up and right it goes from where it started. */
  rise: number;
  drift: number;
  /** The ellipse it may start in - on the rim of, for a hop - and how far it wanders on its way. */
  spread: Size;
  sway: number;
  /** Its size at birth and at death; or at both of these and halfway through, for one that swells. */
  from: Size;
  to: Size;
  swell?: boolean;
  /** Its opacity at the fullest, and the shares of its life it fades in and out over. */
  alpha: number;
  fade: { in: number; out: number };
  /** Its colours over its life. */
  tint: readonly number[];
};

const square = (side: number): Size => ({ width: side, height: side });

/** Along a line as wide as that, rather than over an area. */
const line = (width: number): Size => ({ width, height: 0 });

/** A star flashing in a faint halo, once in a while and in place. */
const flash = (look: { size: number; alpha: number; halo: number; tint: number }): readonly ParticleLayer[] => {
  const shared = {
    light: true,
    count: 1,
    life: 7.5,
    span: { from: 0, to: 0.13 },
    rise: 0,
    drift: 0,
    spread: line(0),
    sway: 0,
    swell: true,
  };
  return [
    {
      ...shared,
      shape: "haze",
      from: square(0.22 * look.size),
      to: square(0.78 * look.size),
      alpha: look.halo,
      fade: { in: 0.45, out: 0.5 },
      tint: [0xb9dcff],
    },
    {
      ...shared,
      shape: "star",
      from: square(0.07 * look.size),
      to: square(look.size),
      alpha: look.alpha,
      fade: { in: 0.25, out: 0.35 },
      tint: [look.tint],
    },
  ];
};

// A slowly pulsing pool of light and a few ascending flecks.
const lairLight = (glow: number, fleck: number, life: number): readonly ParticleLayer[] => [
  {
    shape: "haze",
    light: true,
    count: 2,
    life,
    rise: 0,
    drift: 0,
    spread: line(0),
    sway: 0,
    from: square(110),
    to: square(210),
    swell: true,
    alpha: 0.52,
    fade: { in: 0.5, out: 0.5 },
    tint: [glow],
  },
  {
    shape: "puff",
    light: true,
    count: 5,
    life,
    rise: 185,
    drift: 12,
    spread: line(115),
    sway: 19,
    from: square(26),
    to: square(10),
    alpha: 0.96,
    fade: { in: 0.12, out: 0.55 },
    tint: [fleck, glow],
  },
];

/**
 * The effects, each one its layers from back to front.
 *
 * Smoke and steam are rounded puffs with a feathered rim over a faint haze, which ties them together into
 * one plume. There are enough of them, and they show soon enough, for it to reach down into the chimney.
 * Adding an effect is adding an entry here; only a new silhouette needs a new shape.
 */
export const PARTICLE_EFFECTS = {
  campEmbers: lairLight(0xff841c, 0xffdb75, 1.7),
  nestSpores: lairLight(0x03cedf, 0xafffff, 3.8),
  smoke: [
    {
      shape: "haze",
      count: 10,
      life: 5.6,
      rise: 275,
      drift: 300,
      spread: line(8),
      sway: 14,
      from: { width: 70, height: 56 },
      to: { width: 290, height: 200 },
      alpha: 0.42,
      fade: { in: 0.02, out: 0.75 },
      // darker at the chimney's mouth
      tint: [0x7c8790, 0xb4bec5, 0xd4dce1],
    },
    {
      shape: "puff",
      count: 17,
      life: 5.6,
      rise: 275,
      drift: 300,
      spread: line(8),
      sway: 14,
      from: { width: 54, height: 38 },
      to: { width: 214, height: 136 },
      alpha: 0.6,
      fade: { in: 0.02, out: 0.8 },
      tint: [0x828e97, 0xb9c3ca, 0xdde4e8],
    },
  ],
  steam: [
    {
      shape: "haze",
      count: 10,
      life: 6.2,
      rise: 222,
      drift: 252,
      spread: line(12),
      sway: 14,
      from: { width: 100, height: 72 },
      to: { width: 270, height: 186 },
      alpha: 0.45,
      fade: { in: 0.02, out: 0.75 },
      tint: [0xffffff],
    },
    {
      shape: "puff",
      count: 17,
      life: 6.2,
      rise: 222,
      drift: 252,
      spread: line(12),
      sway: 14,
      from: { width: 80, height: 50 },
      to: { width: 200, height: 126 },
      alpha: 0.64,
      fade: { in: 0.02, out: 0.8 },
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
      spread: line(6),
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
      spread: line(10),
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
      spread: line(6),
      sway: 3,
      from: { width: 20, height: 32 },
      to: { width: 6, height: 14 },
      alpha: 0.95,
      fade: { in: 0.1, out: 0.4 },
      tint: [0xfff0cf, 0xffd98f],
    },
  ],
  // a puddle's: rings running out of it, and droplets jumping off its rim
  ripples: [
    {
      shape: "ripple",
      count: 3,
      life: 4.8,
      rise: 0,
      drift: 0,
      spread: line(0),
      sway: 0,
      from: { width: 120, height: 40 },
      to: { width: 470, height: 160 },
      alpha: 0.85,
      fade: { in: 0.2, out: 0.75 },
      // white on grass and blue on ice, to be seen on both
      tint: [0xe6f8ff, 0x86cdf8, 0x3f97dc],
    },
    {
      shape: "puff",
      count: 6,
      life: 3.6,
      span: { from: 0, to: 0.2 },
      path: "hop",
      rise: 96,
      drift: 95,
      spread: { width: 206, height: 60 },
      sway: 0,
      from: square(34),
      to: square(20),
      alpha: 1,
      fade: { in: 0.1, out: 0.12 },
      tint: [0xe3f6ff, 0x6fbaf5],
    },
  ],
  // the light caught by something smooth, now and then: bright on water, dull on ore
  lensGlint: flash({ size: 190, alpha: 0.9, halo: 0.48, tint: 0x9fffff }),
  glint: flash({ size: 270, alpha: 1, halo: 0.42, tint: 0xffffff }),
  gleam: flash({ size: 190, alpha: 0.4, halo: 0.1, tint: 0xd5e0ec }),
  // the same, small and scattered: the gravel around the ore
  sparkles: [
    {
      shape: "star",
      light: true,
      count: 4,
      life: 5.6,
      span: { from: 0, to: 0.13 },
      rise: 0,
      drift: 0,
      spread: { width: 400, height: 270 },
      sway: 0,
      from: square(10),
      to: square(76),
      swell: true,
      alpha: 0.45,
      fade: { in: 0.3, out: 0.4 },
      tint: [0xe8e0d2],
    },
  ],
  // a slick's: its fumes, the colours of its film, and bubbles growing out of it until they burst
  seep: [
    {
      shape: "haze",
      count: 6,
      life: 6.4,
      rise: 230,
      drift: 170,
      spread: { width: 220, height: 110 },
      sway: 18,
      from: { width: 110, height: 76 },
      to: { width: 260, height: 180 },
      alpha: 0.5,
      fade: { in: 0.3, out: 0.7 },
      tint: [0x1c1410, 0x4f3f42, 0x85757f],
    },
    {
      shape: "puff",
      count: 6,
      life: 6.4,
      rise: 230,
      drift: 170,
      spread: { width: 220, height: 110 },
      sway: 18,
      from: { width: 40, height: 30 },
      to: { width: 170, height: 116 },
      alpha: 0.3,
      fade: { in: 0.3, out: 0.7 },
      tint: [0x2a1f1d, 0x5d4d52, 0x94858f],
    },
    {
      shape: "puff",
      count: 5,
      life: 4.4,
      span: { from: 0, to: 0.7 },
      rise: 0,
      drift: 0,
      spread: { width: 220, height: 130 },
      sway: 0,
      from: square(6),
      to: { width: 58, height: 54 },
      alpha: 0.9,
      fade: { in: 0.1, out: 0.03 },
      tint: [0x120d09, 0x2c1c12],
    },
    {
      shape: "bubble",
      count: 5,
      life: 4.4,
      span: { from: 0, to: 0.7 },
      rise: 0,
      drift: 0,
      spread: { width: 220, height: 130 },
      sway: 0,
      from: square(6),
      to: { width: 64, height: 60 },
      alpha: 0.95,
      fade: { in: 0.1, out: 0.03 },
      tint: [0xb86a34, 0xffc793],
    },
    {
      shape: "ripple",
      count: 5,
      life: 4.4,
      span: { from: 0.7, to: 0.88 },
      rise: 0,
      drift: 0,
      spread: { width: 220, height: 130 },
      sway: 0,
      from: { width: 60, height: 50 },
      to: { width: 150, height: 100 },
      alpha: 0.9,
      fade: { in: 0, out: 1 },
      tint: [0xffc793, 0xe08a4a],
    },
    {
      shape: "haze",
      light: true,
      count: 6,
      life: 9,
      rise: 0,
      drift: 40,
      spread: { width: 230, height: 150 },
      sway: 22,
      from: { width: 130, height: 56 },
      to: { width: 230, height: 100 },
      alpha: 0.5,
      fade: { in: 0.4, out: 0.4 },
      tint: [0xff4f94, 0x8a5bff, 0x18b8d6, 0x4fd67a, 0xffa02e],
    },
  ],
  // what decays: a glow that breathes, and motes of it rising
  radiance: [
    {
      shape: "haze",
      light: true,
      count: 2,
      life: 5.2,
      rise: 0,
      drift: 0,
      spread: line(0),
      sway: 0,
      from: { width: 420, height: 310 },
      to: { width: 620, height: 450 },
      swell: true,
      alpha: 0.42,
      fade: { in: 0.5, out: 0.5 },
      tint: [0x46b81c],
    },
    {
      shape: "haze",
      light: true,
      count: 8,
      life: 5,
      rise: 300,
      drift: 30,
      spread: { width: 250, height: 130 },
      sway: 34,
      from: square(96),
      to: square(46),
      alpha: 0.6,
      fade: { in: 0.15, out: 0.6 },
      tint: [0xa8e83a, 0x55c02a],
    },
    {
      shape: "puff",
      light: true,
      count: 8,
      life: 5,
      rise: 300,
      drift: 30,
      spread: { width: 250, height: 130 },
      sway: 34,
      from: square(26),
      to: square(13),
      alpha: 1,
      fade: { in: 0.15, out: 0.6 },
      tint: [0xf6ffc4, 0xc4f04a],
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
/** How much of either side of its rim a hop leaves from, as a share of the half circle. */
const HOP_ARC = 0.7;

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
  const { span, spread, fade } = layer;
  const age = span ? (lives - life - span.from) / (span.to - span.from) : lives - life;
  if (age < 0 || age > 1) {
    out.x = x;
    out.y = y;
    out.width = 0;
    out.height = 0;
    out.alpha = 0;
    out.tint = layer.tint[0];
    return;
  }
  // another path every life, but always the same size: a layer of a constant one is sent to the GPU once
  const start = particleRandom(seed, index, 3 * life + 1);
  const bend = particleRandom(seed, index, 3 * life + 2);
  const reach = particleRandom(seed, index, 3 * life + 3);
  const size = around(SIZE_VARIANCE, particleRandom(seed, index, -1));

  const left = 1 - age;
  let [right, up] = [0, 0];
  if (layer.path === "hop") {
    // off the rim, to one side or the other: what stands in the middle is not jumped over
    const side = bend < 0.5 ? -1 : 1;
    const angle = Math.PI * HOP_ARC * (start - 0.5);
    right = side * ((spread.width / 2) * Math.cos(angle) + layer.drift * (0.5 + 0.5 * reach) * age);
    up = (spread.height / 2) * Math.sin(angle) + layer.rise * around(RISE_VARIANCE, reach) * 4 * age * left;
  } else {
    // quick at first, slowing down as it spreads, while the wind takes it further and further
    const risen = 1 - left * left * (0.6 + 0.4 * left);
    const blown = age * Math.sqrt(age);
    const wander = layer.sway * Math.sin(2 * Math.PI * (bend + age)) * age;
    const [away, angle] = [Math.sqrt(start) / 2, 2 * Math.PI * reach];
    right = away * Math.cos(angle) * spread.width + layer.drift * blown * around(DRIFT_VARIANCE, reach) + wander;
    up = away * Math.sin(angle) * spread.height + layer.rise * risen * around(RISE_VARIANCE, bend);
  }
  out.x = x + scale * right;
  out.y = y - scale * up;

  const grown = layer.swell ? 4 * age * left : 1 - left * left;
  out.width = scale * size * mix(layer.from.width, layer.to.width, grown);
  out.height = scale * size * mix(layer.from.height, layer.to.height, grown);

  out.alpha = layer.alpha * Math.min(fade.in > 0 ? age / fade.in : 1, fade.out > 0 ? left / fade.out : 1, 1);
  out.tint = tintAt(layer.tint, age);
};

/** How far from its emitter an effect ever draws, at a scale of 1: what tells whether any of it is in view. */
export const effectReach = (effect: ParticleEffect): number =>
  Math.max(
    ...layersOf(effect).map(({ rise, drift, spread, sway, from, to }) => {
      const travel = Math.max(
        rise * (1 + RISE_VARIANCE) + spread.height / 2,
        Math.abs(drift) * (1 + DRIFT_VARIANCE) + spread.width / 2 + sway,
      );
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
  position: layers.some(({ rise, drift, spread, sway }) =>
    [rise, drift, spread.width, spread.height, sway].some((length) => length !== 0),
  ),
  // its size, which Pixi applies to the corners of its quad, and which is nothing while it is not out
  vertex: layers.some(({ span, from, to }) => from.width !== to.width || from.height !== to.height || !!span),
  // its tint and its opacity, packed together
  color: layers.some(({ span, fade, tint }) => fade.in > 0 || fade.out > 0 || tint.length > 1 || !!span),
  // a particle keeps the shape of its layer, upright: neither ever changes
  uvs: false,
  rotation: false,
});
