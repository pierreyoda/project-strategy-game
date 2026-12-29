import {
  Buffer,
  BufferUsage,
  Container,
  Geometry,
  Mesh,
  RenderTarget,
  Shader,
  Sprite,
  State,
  Texture,
  UniformGroup,
  type Renderer,
} from "pixi.js";
import { buildPlanet } from "./geometry";
import vertex from "./planet.vert.glsl?raw";
import fragment from "./planet.frag.glsl?raw";

export const radius = 354;
export function createPlanet(renderer: Renderer, size: number) {
  const target = new RenderTarget({ width: size, height: size, colorTextures: 1, depth: true, antialias: true });
  const texture = new Texture({ source: target.colorTexture });
  const view = new Sprite(texture);
  view.anchor.set(0.5);
  view.width = view.height = (2 * radius) / 0.9;
  const globe = new Container();
  const { terrain, lights, clouds } = buildPlanet();
  function layer(data: Float32Array, opaque = false, points = false) {
    const buffer = new Buffer({ data, usage: BufferUsage.VERTEX | BufferUsage.STATIC });
    const vec = (offset: number) => ({ buffer, format: "float32x3" as const, offset, stride: 40 });
    const geometry = new Geometry({
      topology: points ? "point-list" : "triangle-list",
      attributes: {
        aPosition: vec(0),
        normal: vec(12),
        tint: vec(24),
        kind: { ...vec(36), format: "float32" },
      },
    });
    const angles = new Float32Array([0, 0, -0.3]);
    const uniforms = new UniformGroup({
      angles: { type: "vec3<f32>", value: angles },
      pointScale: { type: "f32", value: (1.35 * size) / 1280 },
    });
    const shader = Shader.from({ gl: { vertex, fragment }, resources: { uniforms } });
    const state = new State();
    state.depthTest = true;
    state.depthMask = opaque;
    state.blend = !opaque;
    globe.addChild(new Mesh({ geometry, shader, state }));
    return {
      angles,
      destroy() {
        geometry.destroy(true);
        shader.destroy();
      },
    };
  }
  // Terrain writes depth. Lights and transparent clouds only test it.
  const surface = layer(terrain, true),
    cities = layer(lights, false, true),
    weather = layer(clouds);
  return {
    view,
    draw(time: number, spin: number, tilt: number) {
      const longitude = time * 0.068 + spin + 0.48;
      surface.angles[0] = cities.angles[0] = longitude;
      weather.angles[0] = longitude + time * 0.026;
      surface.angles[1] = cities.angles[1] = weather.angles[1] = tilt + 0.26;
      renderer.render({ container: globe, target, clear: true, clearColor: [0, 0, 0, 0] });
    },
    destroy() {
      globe.destroy({ children: true });
      surface.destroy();
      cities.destroy();
      weather.destroy();
      texture.destroy();
      target.destroy();
    },
  };
}
