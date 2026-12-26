import sharp from "sharp";
import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL(".", import.meta.url)));
import { frame, mask, sky } from "./badge.mjs";
const folder = process.env.FRESH ? "fresh" : "cast";
const cast = process.argv[2] === "--cast";
const names = cast ? Array.from({ length: 24 }, (_, i) => folder + "/" + (i + 1)) : process.argv.slice(2);
const all = [];
for (let name of names) {
  const input = await sharp(name + ".png")
    .resize(828)
    .extract({ left: 54, top: 0, width: 720, height: 828 })
    .png()
    .toBuffer();
  const hex = await sharp(sky)
    .composite([{ input }, { input: mask, blend: "dest-in" }, { input: frame }])
    .png()
    .toBuffer();
  if (cast) {
    const k = names.indexOf(name);
    const left = 20 + (k % 6) * 258,
      top = 18 + Math.floor(k / 6) * 310;
    all.push({ input: await sharp(hex).resize(240, 276).png().toBuffer(), left, top });
    all.push({
      input: Buffer.from(
        `<svg width="240" height="28"><text fill="#9ebed6" font-family="Helvetica" text-anchor="middle" x="120" y="21" font-size="16">${String(k + 1).padStart(2, "0")}</text></svg>`,
      ),
      left,
      top: top + 276,
    });
    continue;
  }
  const card = await sharp(hex).resize(360, 414).png().toBuffer();
  await sharp(card).toFile(name + "-badge.png");
  all.push({ input: card, left: 22 + 388 * (all.length % 3), top: 15 + 434 * Math.floor(all.length / 3) });
}
await sharp({
  create: {
    width: cast ? 1570 : 1180,
    height: cast ? 1260 : 10 + 434 * Math.ceil(all.length / 3),
    channels: 3,
    background: "#091524",
  },
})
  .composite(all)
  .png()
  .toFile(cast ? folder + "/gallery.png" : "gallery.png");
