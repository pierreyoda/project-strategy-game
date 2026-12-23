/** Habitat: homes stepped like a hillside, each roof the garden of the row above, over a lawn of their own. */
import { mix } from "./lib.mjs";
import { flag, pad2, scrape } from "./parts.mjs";

/** The light of a home, among the cyan of the offices. */
const WARM = "#fbd77a";
const LAWN = mix("food", "deep", 0.42);
const PATH = { opacity: 0.5, "stroke-linecap": "butt" };

/** A strip of lit rooms under a balcony line, a few of them warm. */
const rooms = (d, B, z, n, seed = 0, side = "L") => {
  const strip = side === "L" ? "winL" : "winR",
    [t0, t1] = [0.05, 0.95],
    s = (t1 - t0) / n;
  for (let i = 0; i < n; i++) {
    const k = (i * 7 + seed * 5 + 3) % 5;
    d[strip](B, z, z + 15, {
      t0: t0 + s * i + s * 0.1,
      t1: t0 + s * (i + 1) - s * 0.12,
      fill: k < 2 ? WARM : k < 4 ? "accent" : "dark",
      op: side === "L" ? 1 : 0.55,
    });
  }
  d[strip](B, z - 5, z - 1, { t0: 0.02, t1: 0.98, fill: side === "L" ? "hi" : "lit", op: 0.9 });
};

/** The planted edge of a roof: bushes, and a tree every third one. */
const roofGarden = (d, a, b, w, depth, h) => {
  for (let t = 0; t < w - 26; t += 26) {
    const [x, y] = d.P(a + 12 + t, b + depth - 11, h);
    if (t % 78 === 52) d.tree(x, y + 2, 0.95, t);
    else d.bush(x, y, 0.95);
  }
};

const trees = (d, places) => {
  for (const [a, b, s] of places) d.tree(...d.P(a, b), s, a);
};

/** Rows of homes `[a, b, width, depth, height, floors]`, the highest at the back; `top` draws on its roof. */
const terraces = (d, rows, hides, top) =>
  rows.forEach(([a, b, w, q, h, floors], i) => {
    const B = d.box(a, b, w, q, h, { top: "hi" });
    for (let k = 0; k < floors; k++)
      // a floor the row in front covers is not drawn
      if (h - 20 - k * 24 > hides[i]) rooms(d, B, h - 22 - k * 24, Math.round(w / 24), i + k);
    for (let k = 0; k < Math.floor(h / 24); k++) rooms(d, B, h - 22 - k * 24, 2, i + k, "R");
    if (i) roofGarden(d, a, b, w, q, h);
    else top(b, h);
  });

/** Its three levels. */
export const habitat = [
  (d) => {
    // First homes
    scrape(d);
    d.on("ground", () => {
      const [x, y] = d.P(206, 222);
      d.ell(x, y, 150, 70, LAWN, { opacity: 0.6 });
      d.line([d.P(108, 176), d.P(300, 176)], "hi", 9, { ...PATH, opacity: 0.45 });
    });
    const B = d.box(102, 98, 192, 54, 58, { top: "hi" });
    for (const k of [0, 1]) {
      rooms(d, B, 36 - k * 24, 8, k + 1);
      rooms(d, B, 36 - k * 24, 2, k, "R");
    }
    for (let t = 0; t < 170; t += 26) d.bush(...d.P(116 + t, 141, 58), 0.95);
    d.vent(140, 106, 58, 26, 11);
    d.vent(222, 106, 58, 26, 11);
    d.cabin(84, 208);
    trees(d, [
      [218, 208, 1.4],
      [262, 216, 1.6],
      [240, 254, 1.4],
      [292, 250, 1.3],
    ]);
    flag(d, 74, 170);
  },
  (d) => {
    // Two steps
    pad2(d, { grid: false });
    d.on("ground", () => {
      d.flat(50, 172, 280, 158, LAWN, { opacity: 0.85 });
      d.line([d.P(52, 190), d.P(330, 190)], "hi", 10, PATH);
      d.line([d.P(186, 190), d.P(186, 330)], "hi", 10, PATH);
    });
    terraces(
      d,
      [
        [52, 54, 272, 58, 124, 5],
        [52, 112, 226, 54, 74, 3],
      ],
      [60, -Infinity],
      (b, h) => {
        for (const t of [80, 160]) d.vent(t, b + 14, h, 28, 12);
        const T = d.box(252, 64, 38, 34, 42, { z: h, roof: 6 });
        d.band(T, 22, 34, { t0: 0.1, t1: 0.9 });
        d.mast(271, 80, 44, [[12, 11]], { z: h + 42, w: 6 });
      },
    );
    d.cabin(62, 250);
    trees(d, [
      [222, 220, 1.5],
      [270, 212, 1.4],
      [306, 238, 1.6],
      [234, 286, 1.6],
      [288, 296, 1.5],
      [168, 306, 1.35],
      [164, 226, 1.3],
    ]);
  },
  (d) => {
    // Three steps, around a park
    d.pad({ grid: false });
    terraces(
      d,
      [
        [22, 24, 336, 62, 172, 7],
        [22, 86, 300, 58, 120, 5],
        [22, 144, 250, 58, 70, 3],
      ],
      [106, 56, 0],
      (b, h) => {
        for (const t of [60, 130, 230]) d.vent(t, b + 16, h, 28, 12);
        const T = d.box(286, 36, 40, 34, 44, { z: h, roof: 6 });
        d.band(T, 24, 36, { t0: 0.1, t1: 0.9 });
        d.mast(306, 52, 48, [[12, 12]], { z: h + 44, w: 6 });
      },
    );
    d.on("ground", () => {
      d.poly([d.P(16, 206), d.P(364, 206), d.P(364, 364), d.P(16, 364)], LAWN, { opacity: 0.85 });
      d.line([d.P(20, 226), d.P(364, 226)], "hi", 11, PATH);
      d.line([d.P(196, 226), d.P(196, 364)], "hi", 11, PATH);
    });
    const [x, y] = d.P(264, 290);
    d.ell(x, y, 62, 33, "lit");
    d.ell(x, y + 1, 55, 28.5, "#2f6fb8");
    d.ell(x - 4, y - 1, 48, 23, "water");
    d.line(
      [
        [x - 26, y - 6],
        [x - 4, y - 6],
      ],
      "#fff",
      3.5,
      { opacity: 0.6 },
    );
    d.line(
      [
        [x + 2, y + 7],
        [x + 22, y + 7],
      ],
      "#fff",
      3.5,
      { opacity: 0.45 },
    );
    trees(d, [
      [330, 246, 1.5],
      [346, 296, 1.7],
      [320, 344, 1.5],
      [230, 346, 1.4],
      [168, 256, 1.5],
      [160, 348, 1.6],
      [132, 296, 1.35],
    ]);
    d.cabin(26, 290);
  },
];
