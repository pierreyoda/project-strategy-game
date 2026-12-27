import { fileURLToPath } from "node:url";
import sharp from "sharp";

const source = fileURLToPath(new URL("formation.png", import.meta.url));
const out = fileURLToPath(new URL("../../raw-assets/entities/units{m}{tps}/", import.meta.url));
const frame = { width: 1110, height: 1280, channels: 4, background: "#00000000" };

// Keep the transparent margins in these crops. They were part of the map study's placement.
const units = [
  ["infantry_division", { left: 90, top: 40, width: 534, height: 673 }, { height: 0.56 }],
  ["motorized_division", { left: 735, top: 65, width: 701, height: 617 }, { width: 0.6 }],
  ["light_tank_division", { left: 1493, top: 85, width: 650, height: 590 }, { width: 0.66 }],
];

const clamp = (x) => Math.max(0, Math.min(1, x));

// Isolate cobalt paint while leaving cyan glass, gunmetal, canvas and ivory untouched.
// Retain the painted highlights and shadows under the white, tintable layer.
function splitPaint(base) {
  const mark = Buffer.alloc(base.length);
  for (let i = 0; i < base.length; i += 4) {
    const r = base[i],
      g = base[i + 1],
      b = base[i + 2];
    const blue = Math.min(b - r, (b - g) * 1.6);
    if (blue <= 10 || !base[i + 3]) continue;
    const paint = clamp((blue - 10) / 42);
    const neutral = 0.6 * r + 0.4 * g;
    for (let k = 0; k < 3; k++) base[i + k] = Math.round(base[i + k] * (1 - paint) + neutral * paint);
    mark.fill(255, i, i + 3);
    mark[i + 3] = Math.round(base[i + 3] * paint * clamp((b - neutral) / 170));
  }
  return mark;
}

const shadow = Buffer.from(`<svg width="1110" height="1280" viewBox="0 0 866 1000">
  <ellipse cx="452" cy="614" rx="232" ry="76" fill="#19273a" opacity=".16" transform="rotate(-20 452 614)"/>
</svg>`);
for (const [type, crop, size] of units) {
  const base = await sharp(source).extract(crop).ensureAlpha().raw().toBuffer();
  const mark = splitPaint(base);
  const resize = size.height
    ? { height: Math.round(frame.height * size.height) }
    : { width: Math.round(frame.height * size.width) };
  for (const [pixels, suffix] of [
    [base, ""],
    [mark, "_mark"],
  ]) {
    const { data, info } = await sharp(pixels, { raw: { width: crop.width, height: crop.height, channels: 4 } })
      .resize(resize)
      .png()
      .toBuffer({ resolveWithObject: true });
    const left = Math.round((frame.width - info.width) / 2);
    const top = Math.round(frame.height / 2 - info.height * 0.57);
    const layers = suffix ? [] : [{ input: shadow }];
    layers.push({ input: data, left, top });
    await sharp({ create: frame }).composite(layers).png().toFile(`${out}${type}_formation${suffix}.png`);
  }
}
