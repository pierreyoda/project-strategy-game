import sharp from "sharp";
import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { frame, mask, sky } from "./badge.mjs";

const source = process.env.MAYOR_BAKE;
const target = fileURLToPath(new URL("../../../src/domains/game/ui/settlement/mayors/", import.meta.url));
await mkdir(target, { recursive: true });
const width = 180,
  height = 207;
const parts = [];
for (let i = 0; i < 48; i++) {
  const crop = (suffix) =>
    sharp(join(source, i + suffix + ".png"))
      .resize(828)
      .extract({ left: 54, top: 0, width: 720, height: 828 })
      .png()
      .toBuffer();
  const picture = await sharp(sky)
    .composite([{ input: await crop("") }, { input: mask, blend: "dest-in" }, { input: frame }])
    .png()
    .toBuffer();
  const colors = await sharp(await crop("-mask"))
    .flatten({ background: "black" })
    .composite([
      { input: mask, blend: "dest-in" },
      { input: frame, blend: "dest-out" },
    ])
    .png()
    .toBuffer();
  const left = (i % 8) * width,
    top = Math.floor(i / 8) * height;
  parts.push({ input: await sharp(picture).resize(width, height).png().toBuffer(), left, top });
  parts.push({
    input: await sharp(colors).flatten({ background: "black" }).resize(width, height).png().toBuffer(),
    left,
    top: top + height * 6,
  });
}
await sharp({ create: { width: width * 8, height: height * 12, channels: 4, background: "#00000000" } })
  .composite(parts)
  .webp({ lossless: true })
  .toFile(join(target, "portraits.webp"));
