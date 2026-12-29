import { CanvasSource, Texture } from "pixi.js";
import { random } from "./random";
import { radius } from "./planet/planet";

export const width = 1600,
  height = 900,
  centerX = 1115,
  centerY = 452,
  inclination = -0.265;
export const major = radius * 1.62,
  minor = radius * 0.33;
const { sin, cos, PI } = Math;
export function paint(w: number, h: number, draw: (c: CanvasRenderingContext2D) => void, resolution = 1.2) {
  const canvas = document.createElement("canvas");
  canvas.width = w * resolution;
  canvas.height = h * resolution;
  const c = canvas.getContext("2d")!;
  c.scale(resolution, resolution);
  c.lineJoin = "round";
  draw(c);
  return new Texture({ source: new CanvasSource({ resource: canvas, resolution }) });
}
function stops(g: CanvasGradient, ...colors: string[]) {
  colors.forEach((s, i) => g.addColorStop(i / (colors.length - 1), s));
  return g;
}
function glow(c: CanvasRenderingContext2D, x: number, y: number, r: number, col: string, alpha: number) {
  c.globalAlpha = alpha;
  c.fillStyle = stops(c.createRadialGradient(x, y, 0, x, y, r), col, col + "44", col + "00");
  c.fillRect(x - r, y - r, 2 * r, 2 * r);
  c.globalAlpha = 1;
}
export function sparkle(c: CanvasRenderingContext2D, x: number, y: number, r: number, color: string) {
  c.save();
  c.translate(x, y);
  c.scale(r, r);
  c.fillStyle = color;
  c.fill(new Path2D("M0 -1L.16 -.16L.83 0L.16 .16L0 1L-.16 .16L-.83 0L-.16 -.16Z"));
  c.restore();
}
export function sunset(c: CanvasRenderingContext2D) {
  const rnd = random(122);
  c.fillStyle = stops(c.createLinearGradient(0, 0, 0, 900), "#08172c", "#103351", "#734452", "#e07b4a");
  c.fillRect(0, 0, width, height);
  glow(c, 785, 271, 518, "#f98b4b", 0.84);
  c.fillStyle = stops(c.createLinearGradient(20, 0, 831, 0), "#07162df2", "#0c203acc", "#0c203a00");
  c.fillRect(0, 0, width, height);
  c.save();
  c.translate(centerX, centerY);
  c.strokeStyle = "#ffd19150";
  c.beginPath();
  c.arc(0, 0, 405, 0, 2 * PI);
  c.stroke();
  c.lineWidth = 1.2;
  for (let i = 0; i < 120; i++) {
    const a = (i * PI) / 60,
      r = i % 5 ? 410 : 417;
    c.beginPath();
    c.moveTo(405 * cos(a), 405 * sin(a));
    c.lineTo(r * cos(a), r * sin(a));
    c.stroke();
  }
  c.lineWidth = 1;
  c.strokeStyle = "#fcce9038";
  c.beginPath();
  c.arc(0, 0, 415, 0, 2 * PI);
  c.stroke();
  c.restore();
  c.fillStyle = "#ffb25d25";
  for (let i = 0; i < 48; i++) {
    c.beginPath();
    c.ellipse(rnd() * width, 754 + rnd() * 155, rnd() * 193, 1 + rnd() * 3, 0, 0, 2 * PI);
    c.fill();
  }
}
export function orbit(c: CanvasRenderingContext2D, front: boolean) {
  if (!front) glow(c, centerX, centerY, 520, "#62bacc", 0.3);
  c.beginPath();
  c.ellipse(centerX, centerY, major, minor, inclination, front ? 0 : PI, front ? PI : 2 * PI);
  c.strokeStyle = front ? "#fff1c4ce" : "#ffce8c70";
  c.lineWidth = 1.55;
  c.stroke();
  if (front) glow(c, 814, 252, 124, "#ffb44d", 0.9);
  else {
    glow(c, 846, 220, 289, "#ffb053", 1);
    c.fillStyle = "#fff1b1";
    c.beginPath();
    c.arc(846, 220, 77, 0, 2 * PI);
    c.fill();
  }
}
export function satellite(c: CanvasRenderingContext2D) {
  c.translate(40, 40);
  glow(c, 0, 0, 40, "#ffb968", 0.84);
  c.fillStyle = "#ffe7a7";
  c.fillRect(-23, -1, 46, 2);
  for (const side of [-1, 1]) {
    const x = side * 16;
    c.fillStyle = "#18445d";
    c.fillRect(x - 7, -5, 14, 10);
    c.fillStyle = "#84dbe2";
    for (let i = -1; i <= 1; i++) c.fillRect(x + i * 5 - 0.5, -4, 1, 8);
    c.fillStyle = "#fbebbb";
    c.fillRect(x - 7, -5, 14, 1);
  }
  c.fillStyle = "#fff2c6";
  c.fillRect(-5, -6, 10, 12);
  sparkle(c, 1, -4, 8, "#fffcee");
}
export function foreground(c: CanvasRenderingContext2D) {
  glow(c, 832, 248, 112, "#ffe3a2", 0.78);
  const rnd = random(122);
  function ridge(y: number, amp: number, color: string, trees = false) {
    c.fillStyle = color;
    const path = new Path2D();
    for (let x = -40; x < 1650; x += 4) {
      const z = y + amp * (sin(x * 0.005 + y) + 0.36 * cos(x * 0.023 + y) + 0.15 * sin(x * 0.08) + 0.15 * rnd());
      path.lineTo(x, z);
      if (!trees) continue;
      const h = rnd() * 6 + 10;
      c.beginPath();
      c.moveTo(x, z + 6 - h);
      for (const side of [-1, 1]) {
        const points: [number, number][] = [];
        for (let i = 1; i <= 9; i++) {
          const w = side * (0.024 + i * 0.0184) * h,
            b = z + 6 - h * (1 - i / 10);
          points.push(
            [x + w, b],
            [x + w * 0.58, b - 0.014 * h],
            [x + w * 0.63, b + 0.006 * h],
            [x + w * 0.39, b - 0.012 * h],
          );
        }
        points.push([x + side * h * 0.025, z + 6]);
        for (const point of side < 0 ? points : points.reverse()) c.lineTo(...point);
      }
      c.fill();
    }
    path.lineTo(1650, 940);
    path.lineTo(-40, 940);
    c.fill(path);
  }
  ridge(871, 22, "#202b403d");
  ridge(893, 29, "#1423398a", true);
  const tile = document.createElement("canvas");
  tile.width = tile.height = 320;
  const brush = tile.getContext("2d")!,
    pixels = brush.createImageData(320, 320),
    noise = random(122);
  for (let i = 0; i < pixels.data.length; i += 4) {
    const k = noise() * 255;
    pixels.data.set([k, k, k, 18], i);
  }
  brush.putImageData(pixels, 0, 0);
  c.fillStyle = c.createPattern(tile, "repeat")!;
  c.fillRect(0, 0, width, height);
}
