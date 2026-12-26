import sharp from "sharp";
import { fileURLToPath } from "node:url";
import { coast, meadow, highlands } from "../../src/domains/map/terrainArt.ts";
process.chdir(fileURLToPath(new URL(".", import.meta.url)));
const rows = [
  ["Water", "shallow_water", ["deep_water", "shallow_water", ...coast.slice(0, 3)]],
  ["Grassland", "flat", ["", ...meadow.slice(0, 5)]],
  ["Woodland", "flat", highlands.slice(0, 3)],
  ["Hills", "hills", ["", ...highlands.slice(3, 6), meadow[5]]],
  ["Wooded hills", "hills", meadow.slice(6)],
  ["Mountains", "mountains", ["", ...highlands.slice(6)]],
  ["Ice", "rough_ice", ["ice", "rough_ice", ...coast.slice(3, 6)]],
  ["Glaciers", "rough_ice", coast.slice(6)],
];
const width = 1536,
  height = rows.length * 288;
let labels = "",
  layers = [];
const mask = Buffer.from(
  '<svg xmlns="http://www.w3.org/2000/svg" width="204" height="236"><path d="M102 0L204 59V177L102 236L0 177V59Z"/></svg>',
);
for (const [r, [title, base, frames]] of rows.entries()) {
  const top = 288 * r + 8;
  labels += `<text x="18" y="${top + 125}" fill="#52d4ed" font-size="21">${title}</text>`;
  for (const [c, frame] of frames.entries()) {
    const ground = frame === "ice" || frame.includes("_") ? frame : base;
    const left = 184 + 224 * c;
    const overlays = [];
    if (frame && frame !== ground)
      overlays.push({
        input: await sharp("../../raw-assets/features{m}{tps}/" + frame + ".png")
          .resize(204, 236)
          .png()
          .toBuffer(),
      });
    const input = await sharp("../../raw-assets/ground/terrains{m}/" + ground + ".png")
      .extract({ left: 35 * c, top: 65, width: 204, height: 236 })
      .ensureAlpha()
      .composite([...overlays, { input: mask, blend: "dest-in" }])
      .png()
      .toBuffer();
    layers.push({ input, left, top });
    labels += `<text x="${left + 102}" y="${top + 261}" text-anchor="middle" fill="#dbe6ee" font-size="17">${(frame || base).replaceAll(/[-_]/g, " ")}</text>`;
  }
}
layers.push({
  input: Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}"><g font-family="Helvetica" font-weight="bold">${labels}</g></svg>`,
  ),
  left: 0,
  top: 0,
});
await sharp({ create: { width, height, channels: 3, background: "#0f161f" } })
  .composite(layers)
  .png()
  .toFile("catalog.png");
