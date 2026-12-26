import { Draw } from "../buildings/kit/lib.mjs";
import { pennant } from "../buildings/kit/parts.mjs";
import { fileURLToPath } from "node:url";
import { writeFileSync } from "node:fs";
import sharp from "sharp";
process.chdir(fileURLToPath(new URL(".", import.meta.url)));
const variants = ["Meridian", "Arboretum", "Gateway"];
const stages = ["Foothold", "Colony", "Town", "City", "Capital"];
const nation = "#e85d9a",
  warm = "#ffda80",
  glass = "#214259",
  light = "#e7eff0";
function settlement(v, s) {
  const d = new Draw();
  const poly = (p, c, o) => d.poly(p, c, o),
    line = (p, c, w) => d.line(p, c, w),
    oval = (...args) => d.ell(...args);
  const rect = (x, y, w, h, c) =>
    poly(
      [
        [x, y],
        [x + w, y],
        [x + w, y + h],
        [x, y + h],
      ],
      c,
    );
  const tree = (x, y, k = 1) => d.tree(x, y, k, x);
  function antenna(x, y, h, flag = false) {
    line(
      [
        [x, y],
        [x, y - h],
      ],
      "deep",
      9,
    );
    line(
      [
        [x - 2, y],
        [x - 2, y - h],
      ],
      "hi",
      4,
    );
    if (flag) pennant(d, x, y - h + 84, 84);
    else d.beacon(x, y - h, 9);
  }
  function pod(x, y, r, h, kind = "home") {
    // Chamfered hull with continuous glazing around three front faces.
    const roof = y - h;
    const pts = [
      [x - r, 0],
      [x - 0.29 * r, 0.36 * r],
      [x + 0.22 * r, 0.36 * r],
      [x + r, 0],
    ];
    const edge = pts.map(([a, b]) => [a, roof + b]);
    d.castRound(x, y, r, h);
    function band(i, top, bottom, c, l = 0, u = 1) {
      const [a, b] = edge[i],
        [e, f] = edge[i + 1];
      const P = (t, z) => [a + t * (e - a), b + t * (f - b) + z];
      poly([P(l, top), P(u, top), P(u, bottom), P(l, bottom)], c);
    }
    for (let i = 0; i < 3; i++) {
      band(i, 0, h, ["#afc2ce", "#8ca3b3", "#657c90"][i]);
      band(i, h - 17, h, "wallA");
      band(i, 0, 10, i === 2 ? "mid" : light);
      for (let z = 18; z < h - 29; z += 43) {
        band(i, z, z + 23, i === 2 ? "#1a3447" : glass);
        const n = i === 1 ? 2 : Math.max(2, Math.floor(r / 28));
        for (let j = 0; j < n; j++) {
          let k = (j * 7 + Math.round(x) + z + i) % 9;
          band(
            i,
            z + 4,
            z + 17,
            k < 2 ? warm : k < 4 ? "#467189" : i === 2 ? "#3995b6" : "#67daee",
            (j + 0.12) / n,
            (j + 0.88) / n,
          );
        }
      }
      if (kind === "tower" || kind === "civic") {
        band(i, 7, h - 13, i === 2 ? "#90a5b4" : light, 0, 0.12);
        band(i, 7, h - 13, i === 2 ? "#92a7b3" : "hi", 0.88, 1);
        if (i === 1) {
          band(i, 9, h - 7, "deep", 0.12, 0.88);
          band(i, 12, h - 19, "accent", 0.2, 0.34);
          band(i, 12, h - 19, "#377996", 0.39, 0.51);
          band(i, 12, h * 0.61, nation, 0.56, 0.81);
        }
      } else if (i === 1) {
        band(i, h - 34, h, "deep", 0.16, 0.84);
        band(i, h - 26, h - 5, warm, 0.28, 0.7);
      }
    }
    const top = [
      [x - r, roof],
      [x - r, roof - r * 0.12],
      [x - r * 0.24, roof - r * 0.48],
      [x + r * 0.23, roof - r * 0.48],
      [x + r, roof - r * 0.12],
      [x + r, roof],
      edge[2],
      edge[1],
    ];
    poly(top, light);
    poly(
      top.map(([a, b]) => [x + (a - x) * 0.86, roof + (b - roof) * 0.86]),
      "#c5d5df",
    );
    if (kind === "home") {
      poly(
        [
          [x - r * 0.78, roof + r * 0.06],
          [x - r * 0.55, roof + r * 0.16],
          [x + r * 0.5, roof - r * 0.29],
          [x + r * 0.28, roof - r * 0.39],
        ],
        nation,
      );
      rect(x + r * 0.16, roof - 4, r * 0.39, 11, "mid");
      rect(x + r * 0.16, roof - 8, r * 0.39, 8, "edge");
    } else if (kind === "garden") {
      oval(x, roof, r * 0.72, r * 0.26, "#4e834f");
      for (let j = -1; j < 2; j++) tree(x + j * r * 0.41, roof + 4, j === 0 ? 1.6 : 1.1);
    } else {
      oval(x, roof, r * 0.58, r * 0.22, "dark");
      oval(x, roof - 4, r * 0.38, r * 0.15, "mid");
    }
  }
  function dome(x, y, r) {
    d.castRound(x, y, r, r);
    oval(x, y, r, r * 0.44, "deep");
    oval(x, y - 12, r, r * 0.44, "mid");
    oval(x, y - 21, r, r * 0.44, light);
    const base = y - 22;
    oval(x, base, r * 0.92, r * 0.38, "#20647b");
    d.path(`M${x - r * 0.92} ${base}a${r * 0.92} ${r * 0.86} 0 0 1 ${r * 1.84} 0`, "#2b8ca6");
    oval(x - r * 0.16, base - r * 0.32, r * 0.62, r * 0.47, "#59c0d0");
    oval(x - r * 0.3, base - r * 0.48, r * 0.36, r * 0.19, "#9befe8");
    for (let j = -2; j < 3; j++)
      tree(x + j * r * 0.32, base + r * (0.26 - 0.04 * j * j), r * (0.012 + (j % 2 === 0 ? 0.003 : 0)));
    for (let k of [-0.78, -0.42, 0, 0.42, 0.78]) {
      d.path(
        `M${x} ${base - r * 0.85}Q${x + k * r * 1.19} ${base - r * 0.63} ${x + k * r} ${base + r * 0.38 * Math.sqrt(1 - (k / 0.92) ** 2)}`,
        "none",
        { stroke: "hi", "stroke-width": r * 0.062 },
      );
    }
    oval(x, base - r * 0.83, r * 0.19, r * 0.08, light);
    rect(x - 19, y + r * 0.35 - 25, 38, 25, "deep");
    rect(x - 10, y + r * 0.35 - 21, 20, 17, warm);
  }
  function tower(x, y, r, h) {
    pod(x, y, r, h * 0.68, "tower");
    pod(x, y - h * 0.68, r * 0.75, h * 0.22, "civic");
    pod(x, y - h * 0.9, r * 0.46, h * 0.1, "civic");
    antenna(x, y - h, 52);
  }
  function pad(x, y, r) {
    oval(x, y + 9, r, r * 0.49, "deep");
    oval(x, y, r, r * 0.49, "mid");
    oval(x, y, r * 0.84, r * 0.42, "dark");
    oval(x, y, r * 0.74, r * 0.36, "none", { stroke: warm, "stroke-width": 5, "stroke-dasharray": "22 10" });
    poly(
      [
        [x - 35, y + 7],
        [x + 24, y - 17],
        [x + 11, y + 17],
        [x, y + 3],
      ],
      light,
    );
  }
  function shuttle(x, y) {
    oval(x + 6, y + 5, 37, 12, "deep");
    poly(
      [
        [x - 32, y - 17],
        [x + 10, y - 35],
        [x + 31, y - 23],
        [x + 31, y - 5],
        [x - 11, y + 12],
        [x - 32, y + 2],
      ],
      "mid",
    );
    poly(
      [
        [x - 32, y - 17],
        [x + 10, y - 35],
        [x + 31, y - 23],
        [x - 11, y - 4],
      ],
      "#ffca62",
    );
    poly(
      [
        [x - 29, y - 13],
        [x - 14, y - 4],
        [x - 14, y + 3],
        [x - 29, y - 4],
      ],
      glass,
    );
    line(
      [
        [x - 6, y - 2],
        [x + 26, y - 15],
      ],
      glass,
      7,
    );
  }
  function people(x, y, n) {
    for (let j = 0; j < n; j++) {
      const a = x + j * 16,
        b = y + (j % 2) * 8;
      oval(a + 4, b, 10, 4, "deep", { opacity: 0.4 });
      rect(a - 4, b - 16, 9, 16, j % 2 ? warm : light);
      oval(a, b - 19, 5, 5, "deep");
    }
  }
  function bridge(x, y, X, Y) {
    for (let [z, c, w] of [
      [10, "deep", 36],
      [0, "hi", 32],
      [2, glass, 20],
      [0, "accent", 9],
    ])
      line(
        [
          [x, y + z],
          [X, Y + z],
        ],
        c,
        w,
      );
  }
  const R = [253, 338, 393, 438, 476][s],
    cy = 706 + s * 10;
  const deck = [
    [555 - R, cy - 40],
    [555 - R * 0.36, cy - R * 0.4],
    [555 + R * 0.36, cy - R * 0.4],
    [555 + R, cy - 40],
    [555 + R, cy + 54],
    [555 + R * 0.23, cy + R * 0.49],
    [555 - R * 0.23, cy + R * 0.49],
    [555 - R, cy + 54],
  ];
  poly(
    deck.map(([x, y]) => [x + 22, y + 29]),
    "#17202b",
    { opacity: 0.32 },
  );
  poly(
    deck.map(([x, y]) => [x, y + 18]),
    "wallB",
  );
  poly(deck, "mid");
  poly(
    deck.map(([x, y]) => [555 + (x - 555) * 0.976, cy + (y - cy) * 0.97]),
    s < 2 ? "#596767" : "#455765",
  );
  for (let sign of [-1, 1]) {
    line(
      [
        [555, cy + R * 0.44],
        [555 + sign * R * 0.94, cy + 14],
      ],
      "deep",
      37,
    );
    line(
      [
        [555, cy + R * 0.44],
        [555 + sign * R * 0.94, cy + 14],
      ],
      "mid",
      3,
    );
    for (let j = 0; j < 5; j++)
      d.lamp(555 + sign * R * (0.26 + j * 0.16), cy + R * 0.49 - 10 - j * (R * 0.49 - 54) * 0.208, 6);
  }
  if (s < 2) {
    let x = s ? 764 : 690;
    d.lattice(x, 700, 460, 68, 16, 5, 7);
    pennant(d, x, 460, 103);
    oval(x - 19, 488, 39, 23, "mid");
    oval(x - 23, 481, 37, 22, "edge");
    line(
      [
        [x - 22, 480],
        [x - 36, 451],
      ],
      "dark",
      6,
    );
    if (s) {
      pod(401, 655, 80, 113);
      pod(640, 649, 65, 84);
    }
    pod(527, 710, s ? 144 : 129, 128);
    antenna(530, 575, 61);
    if (s) {
      dome(340, 773, v === 1 ? 113 : 91);
      if (v === 2) pod(768, 777, 94, 105);
      else pad(761, 773, 94);
      pod(534, 831, 84, 71);
    } else {
      for (let j = 0; j < 3; j++) {
        const a = 336 + j * 31;
        poly(
          [
            [a, 727 - j * 13],
            [a + 29, 715 - j * 13],
            [a + 52, 742 - j * 13],
            [a + 23, 754 - j * 13],
          ],
          "#214974",
          { stroke: "hi", "stroke-width": 3 },
        );
      }
      d.crate(221, 310, 31);
    }
    people(588, 784, 3);
    if (s) shuttle(665, 819);
    else {
      shuttle(675, 749);
      rect(481, 716, 62, 18, "mid");
      rect(489, 714, 46, 6, "hi");
    }
  } else {
    const cap = s === 4,
      town = s === 2;
    const L = 555 - R + 81,
      H = 1110 - L;
    if (town) {
      d.lattice(795, 681, 410, 84, 16, 5, 8);
      pennant(d, 795, 410, 100);
      pod(325, 657, 86, 129);
      if (v === 1) dome(523, 692, 155);
      else if (!v) tower(533, 688, 126, 262);
      else {
        pod(470, 686, 94, 207, "civic");
        pod(627, 686, 72, 174, "civic");
        bridge(515, 548, 608, 545);
      }
    } else {
      pod(310, 623, 78, cap ? 238 : 149, "civic");
      pod(806, 628, 70, cap ? 199 : 123, "civic");
      if (cap) d.halo(555, 295, 225, 9, "accent", false, 0.32);
      if (v === 0) {
        tower(555, 646, cap ? 141 : 121, cap ? 512 : 385);
        bridge(296, 525, 468, 457);
        bridge(652, 457, 850, 537);
      } else if (v === 1) {
        tower(470, 627, 111, cap ? 443 : 329);
        tower(644, 633, 82, cap ? 345 : 231);
        bridge(520, 395, 625, 418);
      } else {
        tower(446, 645, 94, cap ? 467 : 351);
        tower(665, 645, 94, cap ? 467 : 351);
        bridge(493, cap ? 306 : 400, 623, cap ? 306 : 400);
        bridge(490, 506, 616, 506);
      }
      if (cap) d.halo(555, 295, 225, 9, "accent", true, 0.32);
      for (let side of [-1, 1]) {
        let x = 555 + side * (cap ? 351 : 319);
        if (v === 1) pod(x, 707, 93, cap ? 219 : 149, "garden");
        else tower(x, 699, 87, (cap ? 276 : 176) - side * 27);
        pod(555 + side * 209, 715, 81, cap ? 178 : 118, "garden");
      }
    }
    if (town) {
      dome(L + 26, 758, 88);
      pod(H - 24, 742, 82, 87);
      pod(708, 699, 62, 111, "garden");
      shuttle(561, 837);
      people(602, 766, 3);
      pod(442, 801, 78, 87, "garden");
      if (v === 2) dome(667, 815, 84);
      else pad(673, 818, 85);
    } else {
      if (v === 1) dome(555, 784, cap ? 169 : 145);
      else if (!v) {
        pod(528, 776, 111, 125, "civic");
        dome(738, 821, 101);
      } else {
        dome(555, 763, 108);
        pod(729, 808, 82, 111, "garden");
      }
      for (let sign of [-1, 1]) {
        const x = 555 + sign * (R - 133);
        pod(x, 794, 70, 89);
        if (sign < 0 || v === 1) pod(555 + sign * 185, 832, 73, sign < 0 ? 114 : 92, "garden");
        if (cap) {
          pod(555 + sign * 121, 901, 65, 75);
          tree(555 + sign * 203, 884, 1.44);
        }
      }
    }
    for (let sign of [-1, 1]) {
      for (let j = 0; j < 3; j++) tree(555 + sign * (R - 90 - j * 33), 807 + j * 17, 1.22 + (j % 2) * 0.38);
    }
    const front = cy + R * 0.47;
    if (!town) {
      if (v === 0) {
        rect(507, 768, 42, 45, "deep");
        rect(514, 774, 28, 33, warm);
        rect(526, 775, 4, 34, "dark");
      }
      if (!cap) shuttle(433, 862);
      else shuttle(312, 856);
      people(527, front - 96, 3);
      for (let sign of [-1, 1]) {
        const x = 555 + sign * 64;
        line(
          [
            [x, front - 52],
            [x, front - 96],
          ],
          "deep",
          7,
        );
        oval(x, front - 98, 9, 6, warm);
      }
    }
    rect(520, front - 77, 70, 86, "mid");
    rect(534, front - 77, 42, 86, v === 2 ? nation : "hi");
    for (let i = 0; i < 5; i++) rect(520, front - i * 10, 70, 3, "dark");
    for (let sign of [-1, 1]) {
      rect(555 + sign * 51 - 8, front - 43, 17, 50, "deep");
      d.lamp(555 + sign * 51, front - 44, 10);
    }
    people(482, front - 66, 2);
    people(595, front - 39, 3);
    pennant(d, 555 - R + 39, cy + 18, town ? 157 : 209);
    if (cap) pennant(d, 555 + R - 64, cy + 18, 209);
  }
  return d.svg();
}
const wrap = (body, w = 1110, h = 1280) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">${body}</svg>`;
const tile = (set, n = "01") => "../../raw-assets/tiles/" + set + "{m}{tps}/" + set + "_tile_" + n + ".png";
const layers = [];
let html = "",
  labels = "";
for (const [v, title] of variants.entries()) {
  const y = v * 470;
  labels += `<text x="25" y="${y + 42}" fill="#3ec6e8" font-size="26">${v + 1}   /   ${title}</text>`;
  html += "<section><h2>0" + (v + 1) + "　" + title + "</h2><div>";
  for (const [s, name] of stages.entries()) {
    let svg = wrap(settlement(v, s));
    html += "<figure>" + svg + "<figcaption>" + name + "</figcaption></figure>";
    const left = 23 + s * 350;
    labels += `<text x="${left + 164}" y="${y + 454}" text-anchor="middle" fill="#c6d6e5" font-size="20">${name}</text>`;
    for (const input of [tile("nature"), Buffer.from(svg)])
      layers.push({ left, top: y + 52, input: await sharp(input).resize(328, 378, { fit: "fill" }).png().toBuffer() });
  }
  html += "</div></section>";
}
layers.push({
  left: 0,
  top: 0,
  input: Buffer.from(wrap('<g font-family="Helvetica" font-weight="bold">' + labels + "</g>", 1774, 1410)),
});
await sharp({ create: { width: 1774, height: 1410, channels: 3, background: "#0f161f" } })
  .composite(layers)
  .png()
  .toFile("refined.png");
writeFileSync(
  "refined.html",
  `<!doctype html><meta charset="utf-8"><title>Settlements · Relay studies</title><style>
@font-face{font-family:Rajdhani;src:url(../../node_modules/@fontsource/rajdhani/files/rajdhani-latin-600-normal.woff2)}
body{background:#090e14;color:#e2e9f1;font:18px Rajdhani,sans-serif;--w:270px;--team:#e85d9a;--tile:url('${tile("nature")}');margin:1%}
header,div{display:flex;align-items:center;gap:1vw;justify-content:center}header{flex-wrap:wrap;position:sticky;top:0;background:#16202b;padding:12px;z-index:2}
section{background:#0f161f;padding:12px;margin:12px 0;overflow:auto}div{width:max-content;margin:auto}
figure{margin:0;width:min(17vw,var(--w));text-align:center;cursor:zoom-in}svg{display:block;width:100%;height:auto;background:var(--tile) center/100% 100% no-repeat}h2{color:#3ec6e8;font-size:21px;margin:0}select,button,dialog{font:inherit;background:#243243;color:white;border:0;padding:5px}input{accent-color:#3ec6e8}dialog figure{width:min(70vh,80vw);cursor:zoom-out}dialog::backdrop{background:#060a10df}
</style><header>SETTLEMENTS　 /　 Terrain <select onchange="document.body.style.setProperty('--tile','url('+this.value+')')">${[
    ["Grass", "nature", "01"],
    ["Ice", "ice", "01"],
    ["Desert", "desert", "01"],
    ["Hills", "nature", "20"],
  ]
    .map(([label, set, n]) => `<option value="${tile(set, n)}">${label}</option>`)
    .join(
      "",
    )}</select> Nation <input type=color value="#e85d9a" oninput="document.body.style.setProperty('--team',this.value)"> Scale <input type=range min=60 max=360 value=270 oninput="document.body.style.setProperty('--w',this.value+'px')"> Click a tile to enlarge</header>${html.replaceAll(nation, "var(--team)")}<dialog onclick="this.close()"></dialog><script>const modal=document.querySelector('dialog');document.querySelectorAll('figure').forEach(el=>el.onclick=()=>{modal.replaceChildren(el.cloneNode(true));modal.showModal()})</script>`,
);
