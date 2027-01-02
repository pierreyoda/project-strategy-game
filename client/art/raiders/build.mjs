import sharp from "sharp";
import { fileURLToPath } from "node:url";
import { ownerColor } from "../../src/domains/game/nations.ts";

const path = (name) => fileURLToPath(new URL(name, import.meta.url));
const frames = [
  [546, 701],
  [747, 653],
  [764, 804, 1066],
  [881, 845, 1084],
  [996, 942, 1123],
];

// Key the rust and violet paint, leaving lamps, visors and ivory trim alone.
// Undo the default tint in the base so compositing the mark restores the painting.
function separate(data, side) {
  const color = ownerColor([{ id: 0, raiders: side }], 0);
  const tint = [color >> 16, (color >> 8) & 255, color & 255];
  const mask = Buffer.alloc(data.length, 255);
  for (let i = 0; i < data.length; i += 4) {
    const r = data[i],
      g = data[i + 1],
      b = data[i + 2];
    const key =
      side === "bandits"
        ? Math.min(r - g, (g - b) * 3, (r - g) * 2 - (g - b))
        : Math.min(b - g, (r - g) * 2, (b - r) * 3);
    let alpha = (Math.min(0.84, Math.max(0, (key - 12) / 100)) * data[i + 3]) / 255;
    for (let k = 0; k < 3; k++) {
      const c = data[i + k],
        t = tint[k];
      alpha = Math.min(alpha, c / t, (255 - c) / (255 - t));
    }
    const a = (mask[i + 3] = Math.floor(alpha * 255));
    if (!a) continue;
    for (let k = 0; k < 3; k++) data[i + k] = Math.round((255 * data[i + k] - a * tint[k]) / (255 - a));
  }
  return mask;
}
for (const side of ["bandits", "aliens"]) {
  const [first, second, building] =
    side === "bandits"
      ? ["bandit_band", "bandit_gun_trucks", "bandit_camp"]
      : ["alien_swarm", "alien_brute", "alien_nest"];
  for (const [index, name] of [
    first + "_formation",
    second + "_formation",
    building + "_1",
    building + "_2",
    building + "_3",
  ].entries()) {
    const input = sharp(path("source/" + name + ".png"));
    const { width, height } = await input.metadata();
    const [maxWidth, maxHeight, baseline] = frames[index];
    const scale = Math.min(maxWidth / width, maxHeight / height) * (first === "alien_swarm" && index === 0 ? 1.12 : 1);
    const w = Math.round(width * scale),
      h = Math.round(height * scale);
    const left = Math.round(555 - w / 2),
      top = Math.round(baseline ? baseline - h : 640 - h * 0.57);
    const raw = { width: w, height: h, channels: 4 };
    const data = await input.resize(w, h, { fit: "fill" }).ensureAlpha().raw().toBuffer();
    const mask = separate(data, side);
    const cy = 640 + 1280 * (baseline ? 0.187 : 0.114);
    const shadow = Buffer.from(
      `<svg xmlns="http://www.w3.org/2000/svg" width="1110" height="1280"><ellipse cx="555" cy="${cy}" rx="${w * 0.45}" ry="88" transform="rotate(-4.58 555 ${cy})" fill="#152a40" opacity=".208"/></svg>`,
    );
    const dest = path("../../raw-assets/entities/" + (baseline ? "buildings" : "units") + "{m}{tps}/" + name);
    for (const mark of [false, true]) {
      const layers = mark ? [] : [{ input: shadow }];
      layers.push({ input: mark ? mask : data, raw, left, top });
      await sharp({ create: { width: 1110, height: 1280, channels: 4, background: "#00000000" } })
        .composite(layers)
        .png()
        .toFile(dest + (mark ? "_mark" : "") + ".png");
    }
  }
}
