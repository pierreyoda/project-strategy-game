import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { depositLayout, depositArt } from "../../src/domains/map/depositArt.ts";
process.chdir(fileURLToPath(new URL(".", import.meta.url)));
const resources = Object.keys(depositArt);
const canvas = (width, height, background = "#00000000") =>
  sharp({ create: { width, height, channels: 4, background } });
const ground = await sharp("../../raw-assets/ground/terrains{m}/flat.png")
  .extract({ left: 75, top: 65, width: 224, height: 258 })
  .ensureAlpha()
  .composite([
    {
      input: Buffer.from(
        '<svg xmlns="http://www.w3.org/2000/svg" width="224" height="258"><path d="M112 0L224 64.5V193.5L112 258L0 193.5V64.5Z"/></svg>',
      ),
      blend: "dest-in",
    },
  ])
  .png()
  .toBuffer();
const preview = [];
let labels = "";
for (const [side, v] of ["A", "B"].entries()) {
  const source = sharp(v + ".png");
  for (const [row, key] of resources.entries()) {
    const top = 316 * row + 44,
      start = side * 752 + 23;
    labels += `<text x="${start}" y="${top - 14}" font-size="22" fill="#58d5ee">${v} / ${key.toUpperCase()}</text>`;
    const parts = [];
    for (let col = 0; col < 3; col++) {
      const cell = await source
        .clone()
        .extract({ left: 362 * col, top: 362 * row, width: 362, height: 362 })
        .png()
        .toBuffer();
      parts.push(await sharp(cell).trim({ threshold: 30 }).png().toBuffer());
    }
    for (const level of [1, 2, 3]) {
      const layers = [];
      for (const [index, [x, y, width]] of depositLayout[level].entries()) {
        const { data, info } = await sharp(parts[index]).resize(width).png().toBuffer({ resolveWithObject: true });
        layers.push({ input: data, left: Math.round(x - width / 2), top: Math.round(y - info.height / 2) });
      }
      const image = await canvas(1110, 1280).composite(layers).png().toBuffer();
      if (v === depositArt[key]) await sharp(image).toFile(`../../raw-assets/deposits{m}{tps}/${key}_${level}.png`);
      const left = start + 240 * (level - 1);
      preview.push(
        { input: ground, top, left },
        { input: await sharp(image).resize(224, 258).png().toBuffer(), top, left },
      );
      labels += `<text x="${left + 112}" y="${top + 278}" font-size="16" text-anchor="middle" fill="#dbe6ee">${["Trace", "Deposit", "Rich"][level - 1]}</text>`;
    }
  }
}
preview.push({
  input: Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="1504" height="1290"><g font-family="Helvetica" font-weight="bold">${labels}</g><path d="M752 0V1290" stroke="#405670"/></svg>`,
  ),
  left: 0,
  top: 0,
});
await canvas(1504, 1290, "#0f161f").composite(preview).png().toFile("compare.png");
