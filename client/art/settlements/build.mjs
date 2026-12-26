import { extractNationMask } from "../nation-mask.mjs";
import sharp from "sharp";
import { fileURLToPath } from "node:url";
import { sprites } from "./layout.mjs";

const local = (path) => fileURLToPath(new URL(path, import.meta.url));
const width = 1110,
  height = 1280;

for (const { name, crop, scale, bottom, px, ph } of sprites) {
  const base = await sharp(local("ivory.png")).extract(crop).raw().toBuffer();
  const mark = extractNationMask(base);
  const w = Math.round(width * scale),
    h = Math.round((w * ph) / px);
  const x = Math.round((width - w) / 2),
    y = Math.round(height * bottom) - h;
  if (x < 0 || y < 0 || y + h > height || x + w > width) throw new Error(name + " exceeds its hex frame");
  for (const [suffix, data] of [
    ["", base],
    ["_mark", mark],
  ]) {
    const path = local(
      "../../raw-assets/entities/settlements{m}{tps}/settlement_" + name.toLowerCase() + suffix + ".png",
    );
    await sharp(data, { raw: { width: crop.width, height: crop.height, channels: 4 } })
      .resize(w, h, { fit: "fill" })
      .extend({ left: x, right: width - w - x, top: y, bottom: height - h - y, background: "#00000000" })
      .png()
      .toFile(path);
  }
}
