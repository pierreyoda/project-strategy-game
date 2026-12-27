import { Texture } from "pixi.js";
import { expect, it, vi } from "vitest";

import { createParticlePass } from "./particlePass";

it("reuses particles and only uploads static UVs when the layout changes", () => {
  const sheet = new Texture();
  const other = new Texture({ source: sheet.source });
  const pass = createParticlePass({ texture: sheet });
  const update = vi.spyOn(pass.view, "update");
  const particle = pass.claim(sheet);
  pass.commit();
  expect(update).toHaveBeenCalledTimes(1);

  pass.claim(sheet).x = 42;
  pass.commit();
  expect(pass.view.particleChildren[0]).toBe(particle);
  expect(update).toHaveBeenCalledTimes(1);

  pass.claim(other);
  pass.commit();
  expect(particle.texture).toBe(other);
  expect(update).toHaveBeenCalledTimes(2);

  pass.commit();
  expect(pass.view.particleChildren).toHaveLength(0);
  expect(pass.claim(sheet)).toBe(particle);
  pass.commit();
  expect(update).toHaveBeenCalledTimes(4);
  pass.view.destroy();
});
