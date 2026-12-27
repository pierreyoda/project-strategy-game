// Run from client/ with: node art/outposts/annexes/compose.mjs [renders folder]
// It lays the three designs of each building side by side, on the hex.
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { frames } from "./frames.mjs";

const local = (path) => fileURLToPath(new URL(path, import.meta.url));
const renders = process.argv[2] ?? local("renders");
const buildings = [
  ["small_arms_factory", "Small arms factory", ["Cartridge works", "Armoury and range", "Rifle works"]],
  ["vehicle_factory", "Vehicle factory", ["Assembly hall", "Assembly dock", "Armoured works"]],
  ["oil_silo", "Oil silo", ["Tank farm", "Buried reservoir", "Fuel point"]],
];
const [tw, th] = [294, 339];
const tile = await sharp(local("../../../raw-assets/tiles/nature{m}{tps}/nature_tile_01.png"))
  .resize(tw, th, { fit: "fill" })
  .png()
  .toBuffer();
for (const [key, title, names] of buildings) {
  const layers = [];
  let labels = `<text x="24" y="44" font-size="32" fill="#e2e9f1">${title}</text>`;
  for (const [row, design] of ["A", "B", "C"].entries()) {
    const top = 70 + row * (th + 70);
    labels += `<text x="24" y="${top + 26}" font-size="24" fill="#55d5ed">${design} / ${names[row]}</text>`;
    for (const level of [1, 2, 3]) {
      const name = `${key}_${design}_${level}`;
      const { full } = await frames(renders, name, level);
      const at = { left: 24 + (level - 1) * (tw + 24), top: top + 40 };
      layers.push(
        { input: tile, ...at },
        { input: await sharp(full).resize(tw, th, { fit: "fill" }).png().toBuffer(), ...at },
      );
    }
  }
  const size = { width: 24 + 3 * (tw + 24), height: 70 + 3 * (th + 70) };
  labels = `<svg xmlns="http://www.w3.org/2000/svg" width="${size.width}" height="${size.height}"><g font-family="Helvetica" font-weight="bold">${labels}</g></svg>`;
  await sharp({ create: { ...size, channels: 3, background: "#0f161f" } })
    .composite([...layers, { input: Buffer.from(labels), left: 0, top: 0 }])
    .png()
    .toFile(local(`${key}.png`));
}
