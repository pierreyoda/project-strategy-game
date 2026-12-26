import { sprites } from "./layout.mjs";
import sharp from "sharp";
import { fileURLToPath } from "node:url";
import { writeFileSync } from "node:fs";
process.chdir(fileURLToPath(new URL(".", import.meta.url)));
const tile = (set, n = "01") => "../../raw-assets/tiles/" + set + "{m}{tps}/" + set + "_tile_" + n + ".png";
let layers = [],
  html = "",
  labels = "";
for (const [i, { name, crop, scale, bottom, px, ph }] of sprites.entries()) {
  const sprite = await sharp("ivory.png").extract(crop).resize(px, ph, { fit: "fill" }).png().toBuffer();
  const x = 18 + 356 * i;
  layers.push(
    { input: await sharp(tile("nature")).resize(340, 392, { fit: "fill" }).png().toBuffer(), left: x, top: 15 },
    { input: sprite, left: x + Math.round((340 - px) / 2), top: 15 + Math.round(392 * bottom - ph) },
  );
  labels +=
    '<text x="' +
    (x + 170) +
    '" y="445" text-anchor="middle" fill="#e2e9f1" font-family="Helvetica" font-size="23" font-weight="bold">' +
    name +
    "</text>";
  html +=
    '<figure><div><img style="width:' +
    scale * 100 +
    "%;bottom:" +
    (1 - bottom) * 100 +
    '%" src="data:image/png;base64,' +
    sprite.toString("base64") +
    '"></div>' +
    name +
    "</figure>";
}
layers.push({
  input: Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" width="1800" height="470">' + labels + "</svg>"),
  left: 0,
  top: 0,
});
await sharp({ create: { width: 1800, height: 470, channels: 3, background: "#0f161f" } })
  .composite(layers)
  .png()
  .toFile("ivory-map.png");
writeFileSync(
  "ivory.html",
  `<!doctype html><meta charset="utf-8"><title>Settlements · Ivory</title><style>
@font-face{font-family:Rajdhani;src:url(../../node_modules/@fontsource/rajdhani/files/rajdhani-latin-600-normal.woff2)}
body{background:#090e14;color:#e2e9f1;font:20px Rajdhani,sans-serif;--tile:url('${tile("nature")}');--size:18vw;margin:2%}header,main{display:flex;align-items:center;justify-content:center;gap:1vw;flex-wrap:wrap;background:#0f161f;padding:24px 0}header{color:#3ec6e8;margin-bottom:12px}figure{margin:0;width:var(--size);text-align:center;cursor:zoom-in}div{position:relative;aspect-ratio:1110/1280;background:var(--tile) center/100% 100%}img{position:absolute;left:50%;transform:translateX(-50%)}select,dialog{font:inherit;background:#243243;color:white;border:0;padding:6px}dialog figure{width:min(72vh,80vw);cursor:zoom-out}dialog::backdrop{background:#060a10df}
</style><header>SETTLEMENTS　 /　 IVORY　 <select onchange="document.body.style.setProperty('--tile','url('+this.value+')')">${[
    ["Grass", "nature"],
    ["Ice", "ice"],
    ["Desert", "desert"],
    ["Hills", "nature", "20"],
  ]
    .map(([label, set, n]) => `<option value="${tile(set, n)}">${label}</option>`)
    .join(
      "",
    )}</select> Tile width <input type=range min=80 max=440 value=280 oninput="document.body.style.setProperty('--size',this.value+'px')"> Click to enlarge</header><main>${html}</main><dialog onclick="this.close()"></dialog><script>const modal=document.querySelector('dialog');document.querySelectorAll('figure').forEach(el=>el.onclick=()=>{modal.replaceChildren(el.cloneNode(true));modal.showModal()})</script>`,
);
