// Run from client/ with node art/outposts/build.mjs.
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { extractNationMask } from "../nation-mask.mjs";

const local = (path) => fileURLToPath(new URL(path, import.meta.url));
const frames = "../../raw-assets/entities/buildings{m}{tps}/";
const [width, height] = [1110, 1280];
// Source bounds in selected.png, then width, height and baseline measured
// on the 236 x 344 concept tiles. Map both axes to the renderer tile.
const sprites = [
  ["fort_1", [111, 78, 493, 432], 228, 208, 267],
  ["extraction_node_1", [569, 100, 968, 458], 230, 198, 279],
  ["observation_post_1", [1093, 18, 1398, 488], 179, 289, 303],
  ["logistics_node_1", [125, 586, 492, 951], 210, 215, 291],
  ["logistics_node_2", [578, 533, 958, 959], 212, 245, 294],
  ["logistics_node_3", [1036, 509, 1435, 964], 213, 279, 296],
];

const [w, h] = [245, 283];
const tile = await sharp(local("../../raw-assets/tiles/nature{m}{tps}/nature_tile_01.png"))
  .resize(w, h, { fit: "fill" })
  .png()
  .toBuffer();
const layers = [];
for (const [index, [key, [x, y, right, bottom], span, rise, baseline]] of sprites.entries()) {
  const crop = { left: x, top: y, width: right - x, height: bottom - y };
  const base = await sharp(local("selected.png")).extract(crop).raw().toBuffer();
  const mark = extractNationMask(base);
  const targetWidth = Math.round((width * span) / 236);
  const targetHeight = Math.round((height * rise) / 344);
  const left = Math.round((width - targetWidth) / 2);
  const top = Math.max(0, Math.round((height * baseline) / 344) - targetHeight);
  const previews = [];
  for (const [suffix, data] of [
    ["", base],
    ["_mark", mark],
  ]) {
    const frame = await sharp(data, { raw: { width: crop.width, height: crop.height, channels: 4 } })
      .resize(targetWidth, targetHeight, { fit: "fill" })
      .extend({
        left,
        top,
        right: width - left - targetWidth,
        bottom: height - top - targetHeight,
        background: "#0000",
      })
      .png()
      .toBuffer();
    await sharp(frame).toFile(local(frames + key + suffix + ".png"));
    const preview = sharp(frame).resize(w, h, { fit: "fill" });
    previews.push(await (suffix ? preview.linear([0.09, 0.48, 1, 1], [0, 0, 0, 0]) : preview).png().toBuffer());
  }
  for (const input of [tile, ...previews])
    layers.push({ input, left: 10 + (index % 3) * 255, top: 10 + Math.floor(index / 3) * 293 });
}
await sharp({ create: { width: 775, height: 596, channels: 3, background: "#101923" } })
  .composite(layers)
  .png()
  .toFile(local("compare.png"));
