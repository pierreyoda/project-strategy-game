import { CanvasSource, Rectangle, Texture } from "pixi.js";
import { createParticlePass, packColor } from "../../shared/particlePass";
import { surface, wave, wrap, fade, T } from "./common";
const { sin, cos } = Math;

export function createLights() {
  const atlas = surface(384, 128);
  const brush = atlas.getContext("2d")!;
  brush.fillStyle = "#fff";
  brush.beginPath();
  brush.arc(64, 64, 62, 0, T);
  brush.fill();
  const g = brush.createRadialGradient(192, 64, 0, 192, 64, 64);
  g.addColorStop(0, "#fff");
  g.addColorStop(0.32, "#ffffff77");
  g.addColorStop(1, "#ffffff00");
  brush.fillStyle = g;
  brush.fillRect(128, 0, 128, 128);
  brush.fillStyle = "#fff";
  brush.fillRect(258, 2, 124, 124);
  const source = new CanvasSource({ resource: atlas, autoGenerateMipmaps: true });
  const sheet = new Texture({ source });
  const [disc, halo, streak] = [0, 128, 256].map((x) => new Texture({ source, frame: new Rectangle(x, 0, 128, 128) }));
  const pass = createParticlePass({
    label: "menu lights and water",
    texture: sheet,
    blendMode: "screen",
    dynamicProperties: { position: true, vertex: true, rotation: true, color: true, uvs: false },
  });
  function emit(texture: Texture, x: number, y: number, w: number, h: number, tint: number, alpha: number, angle = 0) {
    const particle = pass.claim(texture);
    particle.x = x;
    particle.y = y;
    particle.scaleX = w / 128;
    particle.scaleY = h / 128;
    particle.rotation = angle;
    particle.color = packColor(tint, alpha);
  }
  function glow(x: number, y: number, r: number, col: number, a: number, sy = 1) {
    emit(halo, x, y, 2 * r, 2 * r * sy, col, a);
  }
  function spot(x: number, y: number, r: number, col: number, a: number) {
    emit(disc, x, y, 2 * r, 2 * r, col, a);
  }
  function line(x: number, y: number, x1: number, y1: number, w: number, col: number, a: number) {
    emit(streak, (x + x1) / 2, (y + y1) / 2, Math.hypot(x1 - x, y1 - y) + w, w, col, a, Math.atan2(y1 - y, x1 - x));
  }
  let seed = 173;
  const rand = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296;
  const stars = Array.from({ length: 130 }, () => [
    rand() * 1671,
    rand() * 393,
    rand(),
    1 + Math.floor(rand() * 3),
    0.4 + rand() * 0.95,
  ]);
  const dust = Array.from({ length: 95 }, () => [
    rand() * 1671,
    rand() * 490 + 302,
    rand(),
    1 + Math.floor(rand() * 2),
    rand(),
  ]);
  const spray = Array.from({ length: 90 }, () => [rand(), rand(), rand()]);
  function waterfall(x: number, y: number, w: number, h: number, t: number) {
    const sx = w / 74,
      sy = h / 99;
    for (let i = 0; i < 62; i++) {
      const u = wrap(t * (8 + (i % 6)) + i * 0.613),
        px = (i * 17.53) % 71,
        py = u * u * 96;
      const xx = px - 12 * Math.exp(-py * 0.14) + 1.4 * wave(i + u * 0.48);
      line(
        x + xx * sx,
        y + (py - px * 0.105) * sy,
        x + (xx + 5 * Math.exp(-py * 0.15)) * sx,
        y + (py + 4 + u * 13 - px * 0.105) * sy,
        (0.7 + (i % 3) * 0.42) * sx,
        0xd7faff,
        fade(u) * 0.56,
      );
    }
  }

  function draw(t: number) {
    for (const [x, y, a, n, r] of stars) {
      if ((y > 207 && x > 480 && x < 1220) || (y < 190 && x > 481 && x < 1190)) continue;
      const opacity = 0.13 + 0.34 * fade(wrap(a + n * t));
      spot(x, y, r, 0xc0e8ff, opacity);
      if (r > 1.18) glow(x, y, 5, 0x77c5e9, opacity * 0.5);
    }
    glow(452, 327, 142, 0xfa9b51, 0.1 + 0.035 * wave(t));
    for (const [x, y] of [
      [841, 474],
      [463, 443],
      [1163, 527],
      [870, 501],
      [814, 501],
      [741, 553],
      [665, 575],
    ])
      glow(x, y, x === 841 ? 31 : 13, 0xffac49, 0.31 + 0.095 * wave(2 * t + x * 0.001));
    for (const [x, y] of [
      [840, 217],
      [765, 296],
      [915, 296],
      [748, 349],
      [935, 349],
      [646, 349],
      [1172, 478],
    ]) {
      const f = fade(wrap(t * 3 + x / 310));
      glow(x, y, x === 840 ? 24 : 12, 0x66edff, 0.11 + 0.42 * f);
      spot(x, y, x === 840 ? 4 : 1.8, 0xbefaff, 0.15 + 0.36 * f);
    }
    const angle = T * (t - 0.11);
    for (let j = 0; j < 42; j++) {
      const h = angle - 0.006 * j;
      const visible = sin(h) >= 0 || Math.abs(cos(h)) >= 0.25;
      const x = 836 + 106 * cos(h),
        y = 317.5 + 23.4 * sin(h);
      spot(x, y, j === 0 ? 2.45 : 1.15, 0xc2faff, visible ? 0.86 * (1 - j / 42) : 0);
      if (!j) glow(x, y, 11, 0x6beafc, visible ? 0.75 : 0);
    }
    waterfall(851, 666, 74, 98, t);
    waterfall(544, 466, 18, 26, t);
    waterfall(580, 417, 20, 13, t);
    waterfall(499, 392, 14, 13, t);
    for (let i = 0; i < 54; i++) {
      const a = wrap(i * 0.633 + 4 * t),
        x = 784 + a * 126,
        y = 631 + a * 28 + 10 * wave(i * 3.23 + a * 0.42);
      line(x, y, x + 7, y + 1.5, 0.9, 0xb3edff, 0.43 * fade(a));
    }
    for (const [a, b, d] of spray) {
      const u = wrap(a + 7 * t),
        x = 883 + (b - 0.5) * (51 + u * 72),
        y = 759 + 9 * wave(b) - d * 25 * 4 * u * (1 - u) + 7 * u;
      spot(x, y, 0.4 + d, 0xcbeeff, 0.64 * fade(u));
    }
    for (let i = 0; i < 12; i++) {
      const u = wrap(i / 12 + t * 2);
      glow(
        848 + 67 * u + 14 * wave(i * 0.342),
        764 - u * 24 + 5 * wave(i),
        26 + u * 25,
        0xc2eeff,
        0.16 * fade(u),
        0.69,
      );
    }
    for (let i = 0; i < 13; i++) {
      const f = wrap(i * 0.617 + t);
      const x = (i % 2 ? 1220 : 194) + f * 238;
      glow(x, 555 + 89 * wave(i * 0.2) + 15 * wave(f), 104, 0x86b7e6, 0.074 * fade(f), 0.29);
    }
    for (const [x, y, a, n, r] of dust) {
      const u = wrap(t * n + a),
        px = x + u * 47 + 11 * wave(a + u),
        py = y - 73 * u + 9 * wave(u * 2 + x);
      const near = x > 310 && x < 1330 && y < 700,
        op = fade(u) * (0.21 + r * 0.54),
        col = near ? 0xffcd79 : 0x90e4fa;
      spot(px, py, 0.5 + r * 1.18, col, op);
      glow(px, py, 4 + r * 5, col, op * 0.43);
    }

    pass.commit();
  }
  return {
    view: pass.view,
    draw,
    destroy() {
      for (const f of [disc, halo, streak]) f.destroy();
      sheet.destroy(true);
    },
  };
}
