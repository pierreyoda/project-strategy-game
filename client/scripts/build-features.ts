// Run from client/ with pnpm features:build. Transparent overlays leave the shader's ground visible.
import { mkdir, readdir, unlink } from "node:fs/promises";
import sharp from "sharp";
import { highlands, meadow, coast } from "../src/domains/map/terrainArt.ts";

const output = "raw-assets/features{m}{tps}";
await mkdir(output, { recursive: true });
const width = 444,
  height = 512;
const frames = new Set<string>();
for (const [sheet, names, scales] of [
  ["highlands", highlands, [0.86, 0.87, 0.87, 0.91, 0.86, 0.92, 0.89, 0.92, 0.91]],
  ["meadow", meadow, [0.39, 0.33, 0.32, 0.4, 0.39, 0.86, 0.88, 0.88, 0.88]],
  ["coast", coast, [0.46, 0.53, 0.42, 0.83, 0.85, 0.85, 0.9, 0.88, 0.87]],
] as const) {
  const source = sharp(`art/terrain/${sheet}.png`);
  const { width: sw, height: sh } = await source.metadata();
  if (sw !== 1254 || sh !== 1254) throw new Error(`Unexpected ${sheet} sheet dimensions`);
  for (const [index, name] of names.entries()) {
    // The rightmost mountain has a slightly wider footprint than the other two.
    const cols = sheet === "highlands" ? [0, 416, 827, 1254] : [0, 418, 836, 1254];
    const col = index % 3;
    const region = await source
      .clone()
      .extract({ left: cols[col], top: 418 * Math.floor(index / 3), width: cols[col + 1] - cols[col], height: 418 })
      .png()
      .toBuffer();
    const sprite = await sharp(region)
      .trim({ threshold: 30 })
      .resize(Math.round(width * scales[index]))
      .ensureAlpha()
      .raw()
      .toBuffer({ resolveWithObject: true });
    const { data, info } = sprite;
    const left = Math.round((width - info.width) / 2),
      top = Math.round((height - info.height) / 2);
    // Fade the tips of broad clusters just inside the pointy hex, even on a coastline.
    for (let y = 0; y < info.height; y++)
      for (let x = 0; x < info.width; x++) {
        const dx = Math.abs(x + left + 0.5 - width / 2),
          dy = Math.abs(y + top + 0.5 - height / 2);
        const edge = Math.min(width / 2 - dx, height / 2 - dy - (dx * height) / (2 * width));
        const t = Math.max(0, Math.min(1, (edge - 3) / 16));
        const i = (y * info.width + x) * 4 + 3;
        data[i] = Math.round(data[i] * t * t * (3 - 2 * t));
      }
    frames.add(name + ".png");
    await sharp(data, { raw: info })
      .extend({
        left,
        top,
        right: width - info.width - left,
        bottom: height - info.height - top,
        background: "#00000000",
      })
      .png()
      .toFile(`${output}/${name}.png`);
  }
}
// Only the generated bundle is pruned. Original purchased tile sets stay untouched.
for (const file of await readdir(output))
  if (file.endsWith(".png") && !frames.has(file)) await unlink(`${output}/${file}`);
console.log(`${frames.size} feature frames built`);
