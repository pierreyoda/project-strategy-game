import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { extractNationMask } from "../../nation-mask.mjs";

const local = (path) => fileURLToPath(new URL(path, import.meta.url));
// The approved crops use the workshop widths and baselines on a 1110 × 1280 hex.
const frames = [
  { width: 766, height: 804, bottom: 1066 },
  { width: 882, height: 845, bottom: 1084 },
  { width: 999, height: 942, bottom: 1123 },
];

for (const [index, { width, height, bottom }] of frames.entries()) {
  const level = index + 1;
  const { data: base, info: raw } = await sharp(local(`tier-${level}.png`))
    .raw()
    .toBuffer({ resolveWithObject: true });
  const mark = extractNationMask(base);
  const left = Math.round((1110 - width) / 2);
  for (const [suffix, data] of [
    ["", base],
    ["_mark", mark],
  ]) {
    await sharp(data, { raw })
      .resize(width, height, { fit: "fill" })
      .extend({
        left,
        top: bottom - height,
        right: 1110 - left - width,
        bottom: 1280 - bottom,
        background: "#00000000",
      })
      .png()
      .toFile(local(`../../../raw-assets/entities/buildings{m}{tps}/research_lab_${level}${suffix}.png`));
  }
}
