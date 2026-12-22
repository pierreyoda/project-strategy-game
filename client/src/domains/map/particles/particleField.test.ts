import { type Particle, type ParticleContainer, Texture } from "pixi.js";
import { describe, expect, it, vi } from "vitest";

import { PARTICLE_SHAPES, type ParticleEmitter, layersOf } from "./effects";
import { type ParticleField, type ParticleViewport, createParticleField, particlesOpacity } from "./particleField";
import type { ParticleShapes } from "./particleShapes";

const PERIOD = 1000;

/** The shapes, undrawn: there is no canvas to draw on here, and which is which is all that matters. */
const shapes = () => ({
  sheet: new Texture(),
  frames: Object.fromEntries(PARTICLE_SHAPES.map((shape) => [shape, new Texture()])) as ParticleShapes["frames"],
});

const emitter = (effect: ParticleEmitter["effect"], x: number, seed = 1): ParticleEmitter => ({
  effect,
  x,
  y: 50,
  scale: 0.05,
  seed,
});

const around = (x: number): ParticleViewport => ({ left: x - 50, right: x + 50, top: 0, bottom: 100 });

const countOf = (effect: ParticleEmitter["effect"]) => layersOf(effect).reduce((total, { count }) => total + count, 0);

/** What it draws: what covers the map, then what lights it. */
const passesOf = ({ view }: Pick<ParticleField, "view">) => view.children as ParticleContainer[];

const particlesOf = (view: ParticleField["view"]): Particle[] =>
  passesOf({ view }).flatMap(({ particleChildren }) => particleChildren as Particle[]);

const field = (...emitters: ParticleEmitter[]) => {
  const created = createParticleField(shapes());
  created.setEmitters(emitters, PERIOD);
  const [matter] = passesOf(created);
  return { ...created, update: vi.spyOn(matter, "update") };
};

describe("the particles", () => {
  it("fade in from 40 to 64 pixel hexes, and are not even laid out under that", () => {
    expect([20, 40, 52, 64, 256].map(particlesOpacity)).toStrictEqual([0, 0, 0.5, 1, 1]);

    const { view, draw, update } = field(emitter("smoke", 100));
    draw(1, around(100), particlesOpacity(40));
    expect(view.visible).toBe(false);
    expect(particlesOf(view)).toHaveLength(0);
    expect(update).not.toHaveBeenCalled();
  });

  it("are those of the emitters in view, on either copy of the map", () => {
    const { view, draw } = field(emitter("smoke", 100), emitter("flame", 600));
    const drawnAt = (x: number) => {
      draw(1, around(x), 1);
      return particlesOf(view).map((particle) => particle.x);
    };
    expect(drawnAt(100)).toHaveLength(countOf("smoke"));
    expect(drawnAt(600)).toHaveLength(countOf("flame"));
    expect(drawnAt(350)).toHaveLength(0);

    const [first, second] = [drawnAt(100), drawnAt(100 + PERIOD)];
    expect(second).toHaveLength(first.length);
    second.forEach((x, index) => expect(x).toBeCloseTo(first[index] + PERIOD));
  });

  it("send their static properties again only when an emitter comes into view or leaves it", () => {
    const { draw, update } = field(emitter("smoke", 100), emitter("smoke", 180, 2));
    for (let frame = 0; frame < 120; frame++) {
      // panning a little: the same emitter stays in view
      draw(frame / 60, around(100 - frame / 10), 1);
    }
    expect(update).toHaveBeenCalledTimes(1);

    draw(2, around(140), 1);
    expect(update).toHaveBeenCalledTimes(2);
    draw(3, around(140), 1);
    expect(update).toHaveBeenCalledTimes(2);
    draw(4, around(100), 1);
    expect(update).toHaveBeenCalledTimes(3);
  });

  it("change nothing static between two layouts", () => {
    const { view, draw } = field(emitter("smoke", 100), emitter("flame", 110, 2));
    const statics = () => particlesOf(view).map(({ texture, rotation }) => ({ uid: texture.uid, rotation }));
    draw(0, around(100), 1);
    const laidOut = statics();
    expect(new Set(laidOut.map(({ uid }) => uid)).size).toBe(3);
    draw(10, around(100), 1);
    expect(statics()).toStrictEqual(laidOut);
  });

  it("are laid out again for new emitters, even the same number of them", () => {
    const { view, draw, setEmitters, update } = field(emitter("steam", 100));
    draw(1, around(100), 1);
    setEmitters([emitter("flame", 100)], PERIOD);
    draw(1, around(100), 1);
    expect(update).toHaveBeenCalledTimes(2);
    expect(particlesOf(view)).toHaveLength(countOf("flame"));
  });

  it("light the map over those that cover it, each kind in a draw call of its own", () => {
    const { view, draw } = field(emitter("seep", 100), emitter("glint", 110, 2), emitter("smoke", 120, 3));
    draw(1, around(110), 1);
    const [matter, light] = passesOf({ view });
    expect(passesOf({ view })).toHaveLength(2);
    expect([matter.blendMode, light.blendMode]).toStrictEqual(["inherit", "add"]);

    const layers = (["seep", "glint", "smoke"] as const).flatMap((effect) => layersOf(effect));
    const count = (lit: boolean) =>
      layers.filter((layer) => (layer.light ?? false) === lit).reduce((total, layer) => total + layer.count, 0);
    expect(matter.particleChildren).toHaveLength(count(false));
    expect(light.particleChildren).toHaveLength(count(true));
  });

  it("carry the tint and the opacity of their age, packed as Pixi does", () => {
    const { view, draw } = field(emitter("steam", 100));
    draw(1, around(100), 1);
    for (const { color } of particlesOf(view)) {
      // steam is white throughout
      expect(color & 0xffffff).toBe(0xffffff);
      expect(color >>> 24).toBeLessThanOrEqual(0.64 * 0xff + 1);
    }
  });
});
