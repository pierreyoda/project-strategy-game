import { Draw } from "../buildings/kit/lib.mjs";
import { pennant, scrape } from "../buildings/kit/parts.mjs";
import { writeFileSync } from "node:fs";
import sharp from "sharp";
import { fileURLToPath } from "node:url";
process.chdir(fileURLToPath(new URL(".", import.meta.url)));
const names = ["Foothold", "Colony", "Town", "City", "Capital"];
const types = ["D · Relay", "E · Canopy", "F · Citadel"];
function draw(v, s, mode = "full") {
  const d = new Draw(mode);
  const size = [178, 250, 308, 366, 426][s];
  if (s < 2) scrape(d, 190, 190, size);
  else d.pad({ size, wall: 18 + s * 3, lights: s + 1, op: 0.54 });
  function block(a, b, w, h, z = 0, style = "light") {
    const B = d.box(a - w / 2, b - w / 2, w, w, h, { z, n: style });
    for (let i = h - 34; i > 24; i -= 48) {
      d.winL(B, i - 4, i + 19, { fill: "dark", t0: 0, t1: 1 });
      d.winR(B, i - 4, i + 19, { fill: "deep", t0: 0, t1: 1, op: 0.8 });
      d.winL(B, i, i + 12, { n: w > 90 ? 3 : 2, fill: i < 52 ? "#fbd77a" : "accent" });
      d.winR(B, i, i + 12, { n: 2 });
    }
    d.box(a - w / 2 - 3, b - w / 2 - 3, w + 6, w + 6, 10, { z: z + h - 10, top: "edge" });
    if (!z) d.door(B, 0.36, 0.63, 26, "#fbd77a");
    return B;
  }
  function dome(a, b, r) {
    d.cyl(a, b, r, 33, { n: "slate" });
    d.hoop(a, b, r, 17, 25, "accent");
    let [x, y] = d.P(a, b, 33);
    d.ell(x, y, r, r * 0.53, "hi");
    d.path(
      `M${x - r * 0.93} ${y}a${r * 0.93} ${r * 0.88} 0 0 1 ${r * 1.86} 0a${r * 0.93} ${r * 0.47} 0 0 1 ${-r * 1.86} 0`,
      "#37677c",
    );
    d.ell(x - r * 0.16, y - r * 0.22, r * 0.7, r * 0.56, "#5ca8bb");
    d.ell(x - r * 0.32, y - r * 0.43, r * 0.35, r * 0.23, "#9bdfec");
    for (let k of [-0.7, 0, 0.7])
      d.path(`M${x} ${y - r * 0.85}Q${x + k * r} ${y - r * 0.5} ${x + k * r} ${y + r * (k ? 0.32 : 0.48)}`, "none", {
        stroke: "hi",
        "stroke-width": 6,
      });
    d.ell(x, y - r * 0.83, r * 0.19, r * 0.1, "edge");
  }
  function spire(a, b, w, h) {
    block(a, b, w, h);
    block(a, b, w * 0.68, 62, h);
    d.box(a - 14, b - 14, 28, 28, 27, { z: h + 62, n: "slate" });
    d.beacon(...d.P(a, b, h + 100), 10);
  }
  const m = 190 - size / 2 + 42,
    n = 380 - m;
  if (s < 2) {
    if (s === 1) {
      d.cyl(125, 115, 40, 100);
      d.cyl(182, 96, 26, 74);
    }
    d.lattice(688, 686, 430, 48, 11, 4, 7);
    pennant(d, 688, 430, 91);
    if (v === 1) dome(178, 180, 99);
    else {
      let B = block(167, 176, 112, v === 2 ? 94 : 80);
      d.vent(135, 148, v === 2 ? 94 : 80);
      if (v === 2) d.box(149, 157, 60, 54, 30, { z: 94, n: "slate" });
      d.band(B, 56, 74);
    }
    if (!s) {
      d.flat(61, 235, 65, 56, "deep");
      for (let i = 0; i < 3; i++) d.flat(64 + i * 20, 238, 17, 49, "#4883a8");
      d.crate(184, 265, 30);
    } else {
      if (v === 0) dome(108, 292, 69);
      else block(105, 288, 76, v === 1 ? 68 : 104);
      if (v === 2) block(289, 125, 72, 82);
      else {
        d.cyl(299, 151, 64, 14, { n: "dark" });
        d.halo(...d.P(299, 151, 15), 49, 5);
      }
      block(269, 265, 64, 62);
    }
  } else {
    const cap = s === 4;
    if (v === 0) {
      if (s > 2) {
        spire(m, n, 78, cap ? 238 : 151);
        spire(n, m, 78, cap ? 191 : 110);
      } else {
        d.lattice(735, 672, 427, 67, 13, 4, 7);
        d.beacon(735, 423);
        dome(m, n, 60);
      }
      const h = [0, 0, 123, 259, 380][s];
      if (cap) d.halo(555, 350, 189, 8, "accent", false, 0.32);
      spire(157, 157, 130, h);
      if (s > 2) {
        for (let side of [0, 1]) {
          const at = (a, b) => (side ? [b, a] : [a, b]);
          block(...at(110, n - 52), 63, cap ? 136 : 88);
          block(...at(258, n - 88), 57, cap ? 93 : 64);
          if (cap) block(...at(291, n - 35), 54, 65);
        }
      }
      if (cap) d.halo(555, 350, 189, 8, "accent", true, 0.32);
      if (s > 2) {
        block(208, n, 78, 86);
        dome(n, 210, 61);
      }
    } else if (v === 1) {
      const r = 90 + s * 13;
      d.cyl(181, 181, r + 12, 24, { n: "slate" });
      if (s > 2) {
        spire(79, 92, 76, cap ? 327 : 211);
        spire(177, 79, 64, cap ? 251 : 141);
      }
      dome(181, 181, r);
      if (cap) {
        dome(m, n, 74);
        dome(n, m, 74);
        d.halo(...d.P(181, 181, 42), r + 9, 7, "accent", true);
      }
      if (s > 2) {
        for (let a of [142, 214]) {
          block(a, n - 49, 49, 60);
          block(n - 49, a, 49, 60);
        }
      }
      if (!cap) {
        block(m, n, 72, 84);
        block(n, m, 72, 69);
      }
      for (let i = 0; i < 4; i++) {
        d.tree(...d.P(n, 155 + i * 29), 1.5, i);
        d.tree(...d.P(155 + i * 29, n), 1.3, 9 + i);
      }
    } else {
      let h = 70 + s * 22;
      block(158, 158, 194, h, 0, "slate");
      block(158, 158, 145, h - 24, h);
      if (cap) {
        for (let a of [114, 202]) {
          block(a, 156, 62, 149, 2 * h - 24);
          block(a, 156, 42, 38, 2 * h + 125, "slate");
          d.beacon(...d.P(a, 156, 2 * h + 174), 10);
        }
        d.halo(...d.P(158, 156, 2 * h + 66), 137, 7, "accent", false, 0.32);
      } else block(158, 158, 90, s === 2 ? 46 : 105, 2 * h - 24, "slate");
      for (let [a, b, w, q] of [
        [m, n, n - m, 24],
        [n, m, 24, n - m],
      ])
        d.box(a - 12, b - 12, w, q, 46, { n: "dark" });
      for (let [a, b] of [
        [m, n],
        [n, m],
      ]) {
        block(a, b, 76, 66 + s * 15);
        d.beacon(...d.P(a, b, 78 + s * 15), 8);
      }
    }
    const gate = block(n, n, 72, 74);
    d.band(gate, 51, 71, { t0: 0, t1: 1 });
    d.winR(gate, 51, 71, { t0: 0, t1: 1, fill: "nation", nation: true, op: 1 });
    d.vent(n - 25, n - 24, 74, 22);
    pennant(d, ...d.P(n + 15, n - 8, 74), 113);
  }
  return d.svg();
}
const wrap = (x) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="1110" height="1280" viewBox="0 0 1110 1280">${x}</svg>`;
const tile = (set, num = "01") => "../../raw-assets/tiles/" + set + "{m}{tps}/" + set + "_tile_" + num + ".png";
let layers = [],
  labels = "",
  html = "";
for (let [v, title] of types.entries()) {
  html += "<section><h2>" + title + "</h2>";
  let top = v * 355;
  labels += `<text x="14" y="${top + 39}" fill="#3ec6e8" font-size="25">${title}</text>`;
  for (let [s, name] of names.entries()) {
    let left = 29 + s * 272;
    let svg = wrap(draw(v, s));
    html += "<figure>" + svg + "<figcaption>" + name + "</figcaption></figure>";
    for (let input of [tile("nature"), Buffer.from(svg)])
      layers.push({
        input: await sharp(input).resize(246, 284, { fit: "fill" }).png().toBuffer(),
        top: top + 48,
        left,
      });
    labels += `<text x="${left + 123}" y="${top + 36}" fill="#e2e9f1" text-anchor="middle" font-size="18">${s ? name : ""}</text>`;
  }
  html += "</section>";
}
labels = labels
  .replaceAll('font-size="25"', 'font-size="21"')
  .replaceAll('x="152"', 'x="202"')
  .replaceAll('font-size="18"></text>', 'font-size="18">Foothold</text>');
layers.push({
  input: Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="1392" height="1065"><g font-family="Helvetica" font-weight="bold">${labels}</g></svg>`,
  ),
  top: 0,
  left: 0,
});
await sharp({ create: { width: 1392, height: 1065, channels: 3, background: "#0f161f" } })
  .composite(layers)
  .png()
  .toFile("studies.png");
writeFileSync(
  "index.html",
  `<!doctype html><meta charset="utf-8"><title>Settlement studies</title><style>
@font-face{font-family:Rajdhani;src:url(../../node_modules/@fontsource/rajdhani/files/rajdhani-latin-600-normal.woff2)}
body{background:#090e14;color:#e2e9f1;font:18px Rajdhani,sans-serif;--w:230px;--team:#e85d9a;--tile:url('${tile("nature")}');margin:2%}
header,section{display:flex;align-items:center;gap:1vw;justify-content:center;padding:12px;background:#0f161f;margin-bottom:8px}header{flex-wrap:wrap;position:sticky;top:0;background:#16202b}
figure{margin:0;width:min(15vw,var(--w));text-align:center}svg{display:block;width:100%;height:auto;background:var(--tile) center/100% 100% no-repeat}h2{width:125px;color:#3ec6e8;font-size:21px}select{font:inherit;background:#243243;color:white;border:0;padding:5px}input{accent-color:#3ec6e8}
</style><header>SETTLEMENTS　 /　 Terrain <select onchange="document.body.style.setProperty('--tile','url('+this.value+')')">${[
    ["Grass", "nature", "01"],
    ["Ice", "ice", "01"],
    ["Desert", "desert", "01"],
    ["Hills", "nature", "20"],
  ]
    .map(([label, set, n]) => `<option value="${tile(set, n)}">${label}</option>`)
    .join(
      "",
    )}</select> Nation <input type=color value="#e85d9a" oninput="document.body.style.setProperty('--team',this.value)"> Scale <input type=range min=60 max=320 value=230 oninput="document.body.style.setProperty('--w',this.value+'px')"></header>${html.replaceAll("#e85d9a", "var(--team)")}`,
);
