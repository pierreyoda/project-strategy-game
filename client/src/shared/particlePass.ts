import { Particle, ParticleContainer, type ParticleContainerOptions, type Texture } from "pixi.js";

/** A particle's colour as Pixi packs it: its opacity, then its tint from blue to red. */
export const packColor = (tint: number, alpha: number): number =>
  ((Math.round(alpha * 0xff) << 24) | ((tint & 0xff) << 16) | (tint & 0xff00) | (tint >> 16)) >>> 0;

/** Pooled particles sharing a texture source and blend mode. Request frames
 * in draw order, then commit once. Only layout changes invalidate static UVs. */
export function createParticlePass(options: ParticleContainerOptions) {
  const view = new ParticleContainer(options);
  const pool: Particle[] = [];
  let next = 0;
  let changed = false;
  const claim = (texture: Texture) => {
    const particle = (pool[next] ??= new Particle({ texture, anchorX: 0.5, anchorY: 0.5 }));
    if (particle.texture !== texture || view.particleChildren[next] !== particle) {
      particle.texture = texture;
      view.particleChildren[next] = particle;
      changed = true;
    }
    next++;
    return particle;
  };
  const commit = (force = false) => {
    if (force || changed || view.particleChildren.length !== next) {
      view.particleChildren.length = next;
      view.update();
    }
    changed = false;
    next = 0;
  };
  return { view, claim, commit };
}
