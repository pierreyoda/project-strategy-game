/**
 * Draws the outposts: a comparison sheet of the two designs of each, and the base and nation-mask
 * frames of the one in use. Run from `client/` as `node art/outposts/build.mjs`.
 */
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { extractNationMask } from "../nation-mask.mjs";
import { outposts } from "./outposts.mjs";

const local = (path) => fileURLToPath(new URL(path, import.meta.url));
const [W, H] = [1110, 1280];
const frames = "../../raw-assets/entities/buildings{m}{tps}/";

/** The design in use of each outpost. */
const PICKS = { fort: "A", extraction_node: "A", observation_post: "A", logistics_node: "A" };

const raster = (scene) => sharp(Buffer.from(scene.svg()));

const layers = [];
let labels = "";
const [w, h] = [245, 283];
const tile = await sharp(local("../../raw-assets/tiles/nature{m}{tps}/nature_tile_01.png"))
  .resize(w, h, { fit: "fill" })
  .png()
  .toBuffer();

/** Where each outpost goes on the sheet: its row, and the column its first level takes. */
const PLACES = {
  fort: [0, 0],
  extraction_node: [0, 1],
  observation_post: [0, 2],
  logistics_node: [1, 0],
};

for (const [key, outpost] of Object.entries(outposts)) {
  const [row, column] = PLACES[key];
  for (const [side, design] of ["A", "B"].entries()) {
    for (let level = 1; level <= outpost.levels; level++) {
      const png = await raster(outpost[design](level)).png().toBuffer();
      const left = 22 + side * 825 + (column + level - 1) * 269;
      const top = 52 + row * 365;
      layers.push({ input: tile, left, top }, { input: await sharp(png).resize(w, h).png().toBuffer(), left, top });
      const name = outpost.levels > 1 ? `${outpost.title}, level ${level}` : outpost.title;
      labels += `<text x="${left + w / 2}" y="${top + h + 24}" font-size="17" fill="#dbe6ee" text-anchor="middle">${name}</text>`;
      if (PICKS[key] !== design) continue;
      const base = await sharp(png).ensureAlpha().raw().toBuffer();
      const mark = extractNationMask(base);
      for (const [suffix, data] of [
        ["", base],
        ["_mark", mark],
      ])
        await sharp(data, { raw: { width: W, height: H, channels: 4 } })
          .png()
          .toFile(local(`${frames}${key}_${level}${suffix}.png`));
    }
  }
}
const [sheetWidth, sheetHeight] = [1650, 780];
layers.push({
  input: Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${sheetWidth}" height="${sheetHeight}"><g font-family="Helvetica" font-weight="bold"><g font-size="26" fill="#55d5ed"><text x="22" y="34">A</text><text x="847" y="34">B</text></g>${labels}</g><path d="M815 0V${sheetHeight}" stroke="#405670"/></svg>`,
  ),
  left: 0,
  top: 0,
});
await sharp({ create: { width: sheetWidth, height: sheetHeight, channels: 3, background: "#0f161f" } })
  .composite(layers)
  .png()
  .toFile(local("compare.png"));
