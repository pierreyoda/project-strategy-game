import { Container, Rectangle, Sprite, Texture, type Renderer } from "pixi.js";
import { createParticlePass, packColor } from "../../shared/particlePass";
import { random } from "./random";
import { createPlanet } from "./planet/planet";
import {
  width,
  height,
  centerX,
  centerY,
  inclination,
  major,
  minor,
  paint,
  orbit,
  satellite,
  sparkle,
  sunset,
  foreground,
} from "./artwork";

function createStars() {
  const sheet = paint(
    64,
    32,
    (c) => {
      c.fillStyle = "#c7e4ff";
      c.beginPath();
      c.arc(16, 16, 15, 0, Math.PI * 2);
      c.fill();
      sparkle(c, 48, 16, 16, "#edfaf7");
    },
    1,
  );
  const [disc, star] = [0, 32].map((x) => new Texture({ source: sheet.source, frame: new Rectangle(x, 0, 32, 32) }));
  const pass = createParticlePass({
    label: "Menu stars",
    texture: sheet,
    dynamicProperties: { position: false, vertex: false, rotation: false, color: true, uvs: false },
  });
  const rnd = random(82);
  const stars = Array.from({ length: 320 }, (_, i) => {
    const x = rnd() * width,
      y = rnd() * height,
      r = 0.3 + rnd() ** 5 * 1.8;
    const particle = pass.claim(i % 29 ? disc : star);
    particle.x = x;
    particle.y = y;
    particle.scaleX = particle.scaleY = i % 29 ? r / 15 : 6 / 16;
    return particle;
  });
  pass.commit();
  return {
    view: pass.view,
    draw(time: number) {
      for (const p of stars) p.color = packColor(0xffffff, 0.42 + 0.28 * Math.sin(p.x + time * 0.8));
    },
    destroy() {
      disc.destroy();
      star.destroy();
      sheet.destroy(true);
    },
  };
}

export function createBackdrop(stage: Container, renderer: Renderer, size: number) {
  const planet = createPlanet(renderer, size);
  planet.view.position.set(centerX, centerY);
  const stars = createStars();
  const sky = new Sprite(paint(width, height, sunset));
  const back = new Sprite(paint(width, height, (c) => orbit(c, false)));
  const front = new Sprite(paint(width, height, (c) => orbit(c, true)));
  const craft = new Sprite(paint(80, 80, satellite, 3));
  craft.anchor.set(0.5);
  const flare = new Sprite(paint(80, 80, (c) => sparkle(c, 40, 40, 31, "#fff5ce"), 2));
  flare.anchor.set(0.5);
  flare.position.set(814, 252);
  const horizon = new Sprite(paint(width, height, foreground));
  const textures = [sky, back, front, craft, flare, horizon].map((sprite) => sprite.texture);
  stage.addChild(sky, stars.view, back, planet.view, front, craft, flare, horizon);
  return {
    draw(time: number, spin: number, tilt: number) {
      stars.draw(time);
      planet.draw(time, spin, tilt);
      const angle = time * 0.104 + 1.93,
        x = major * Math.cos(angle),
        y = minor * Math.sin(angle);
      craft.position.set(
        centerX + x * Math.cos(inclination) - y * Math.sin(inclination),
        centerY + x * Math.sin(inclination) + y * Math.cos(inclination),
      );
      craft.rotation = inclination + Math.atan2(minor * Math.cos(angle), -major * Math.sin(angle));
      const index = y >= 0 ? 5 : 3;
      if (stage.getChildIndex(craft) !== index) stage.setChildIndex(craft, index);
      flare.scale.set(1 + 0.1 * Math.sin(time * 2));
    },
    destroy() {
      stars.destroy();
      planet.destroy();
      for (const texture of textures) texture.destroy(true);
    },
  };
}
