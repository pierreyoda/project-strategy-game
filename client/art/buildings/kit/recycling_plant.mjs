/** Recycling plant: scrap in, ingots out, an arc furnace between the two. */
import { mix } from "./lib.mjs";
import { flag, pad2, scrape } from "./parts.mjs";

/** The colours in a heap of scrap. */
const SCRAP = ["#a9b6c4", "#8a6a55", "#c98a5a", "#6b7e8e", "#dbe6ee", "#5e8fa8", "#b9705a"];
/** The melt in its vessel under three electrodes. */
function furnace(d, a, b, s) {
  const [x, y] = d.P(a, b),
    H = 52 * s;
  d.ell(x, y - 6 * s, 78 * s, 40 * s, "oil", { opacity: 0.25 });
  d.cyl(a, b, 50 * s, H, { n: "dark", cap: "open", lip: 0.84, bands: [0.5] });
  d.ell(x, y - 50 * s, 40 * s, 20 * s, "#ff9b3d");
  d.ell(x, y - 50 * s, 28 * s, 14 * s, "#ffe39a");
  for (const q of s > 0.7 ? [-17, 0, 17] : [0]) {
    d.line(
      [
        [x + q * s, y - (q ? 53 : 46) * s],
        [x + q * s, y - 118 * s],
      ],
      "deep",
      11 * s,
    );
    d.line(
      [
        [x + (q - 2) * s, y - 52 * s],
        [x + (q - 2) * s, y - 118 * s],
      ],
      "mid",
      5 * s,
    );
    d.ell(x + q * s, y - (q ? 53 : 46) * s, 8 * s, 5 * s, "#fff6d8");
  }
  for (const q of [-34, 34])
    d.line(
      [
        [x + q * s, y - 114 * s],
        [x + q * s, y - 34 * s],
      ],
      "mid",
      7 * s,
    );
  d.line(
    [
      [x - 34 * s, y - 114 * s],
      [x + 34 * s, y - 114 * s],
    ],
    "lit",
    11 * s,
  );
}

const ingots = (d, a, b, cols) =>
  cols.forEach((c, i) =>
    d.box(a + i * 22.5, b, 16, 26, 10, { z: 12, top: c, left: mix(c, "deep", 0.15), right: mix(c, "deep", 0.4) }),
  );

/** Its three levels. */
export const recyclingPlant = [
  (d) => {
    // Crucible
    scrape(d);
    d.stack(252, 92, 10, 118, { bands: [0.7] });
    d.heap(134, 116, 64, 54, "#7f8d99", 9, { bits: 15, cols: SCRAP });
    d.box(192, 134, 82, 74, 10, { n: "slate" });
    d.pipe(
      [
        [252, 110, 26],
        [252, 146, 26],
        [240, 168, 26],
      ],
      12,
    );
    furnace(d, 230, 172, 0.72);
    d.cabin(80, 214);
    d.box(182, 236, 84, 38, 12, { n: "dark" });
    ingots(d, 188, 242, ["#ffb25a", "#b8653f", "#93a8b8"]);
    flag(d, 66, 172);
  },
  (d) => {
    // Melt shop
    pad2(d);
    const s = d.stack(76, 62, 16, 208, { bands: [0.6, 0.78] });
    d.emits("smoke", s.x, s.t, 0.52);
    const H = d.box(86, 66, 172, 108, 122, { seams: 4, roof: true });
    d.winL(H, 0, 88, { t0: 0.1, t1: 0.9, fill: "#1a1412" });
    d.winL(H, 0, 60, { t0: 0.1, t1: 0.9, fill: "oil", op: 0.28 });
    d.winL(H, 0, 32, { t0: 0.18, t1: 0.82, fill: "oil", op: 0.35 });
    d.winL(H, 84, 89, { t0: 0.1, t1: 0.9, fill: "credits" });
    d.band(H, 98, 111, { t0: 0.1, t1: 0.9 });
    d.winR(H, 24, 50, { n: 3 });
    d.winR(H, 74, 94, { n: 3, op: 0.3 });
    {
      const M = d.box(108, 90, 124, 42, 24, { z: 122, top: "lit", left: "mid", right: "dark" });
      d.winL(M, 6, 17, { n: 6, fill: "oil", op: 0.95 });
    }
    furnace(d, 164, 180, 0.84);
    d.heap(302, 104, 48, 48, "#7f8d99", 7, { bits: 12, cols: SCRAP });
    d.box(202, 226, 106, 38, 12, { n: "dark" });
    ingots(d, 210, 232, ["#ffe39a", "#e8803a", "#8d7469", "#a9b6c4"]);
    d.cabin(66, 252);
    for (let i = 0; i < 3; i++) d.box(196 + i * 24, 288, 18, 28, 12, { top: "hi" });
    for (let i = 0; i < 2; i++) d.box(208 + i * 24, 288, 18, 28, 12, { z: 12, top: "edge" });
    d.crate(284, 286, 24, { mark: "metals" });
  },
  (d) => {
    // Arc furnace
    d.pad();
    d.stack(54, 40, 20, 262, { bands: [0.6, 0.78] });
    d.emits("smoke", ...d.P(54, 40, 278), 0.7);
    // the melt shop: open on its left flank, the furnace glowing inside
    const H = d.box(78, 44, 220, 130, 150, { n: "light", seams: 5, roof: true });
    d.winL(H, 0, 112, { t0: 0.1, t1: 0.9, fill: "#1a1412" });
    d.winL(H, 0, 76, { t0: 0.1, t1: 0.9, fill: "oil", op: 0.28 });
    d.winL(H, 0, 40, { t0: 0.18, t1: 0.82, fill: "oil", op: 0.35 });
    d.band(H, 122, 137, { t0: 0.1, t1: 0.9 });
    d.winL(H, 108, 114, { t0: 0.1, t1: 0.9, fill: "credits" });
    d.winR(H, 30, 60, { n: 4 });
    d.winR(H, 90, 112, { n: 4, op: 0.3 });
    {
      const M = d.box(108, 74, 160, 50, 30, { z: 150, top: "lit", left: "mid", right: "dark" });
      d.winL(M, 8, 22, { n: 8, fill: "oil", op: 0.95 });
    }
    // furnace vessel, three electrodes, the pour
    const [x, y] = d.P(170, 178);
    d.ell(x, y - 6, 78, 40, "oil", { opacity: 0.25 });
    d.cyl(170, 178, 50, 52, { n: "dark", cap: "open", lip: 0.84, bands: [0.5] });
    d.ell(x, y - 50, 40, 20, "#ff9b3d");
    d.ell(x, y - 50, 28, 14, "#ffe39a");
    for (const q of [-17, 0, 17]) {
      d.line(
        [
          [x + q, y - 50 + (q ? -3 : 4)],
          [x + q, y - 128],
        ],
        "deep",
        11,
      );
      d.line(
        [
          [x + q - 2, y - 52],
          [x + q - 2, y - 128],
        ],
        "mid",
        5,
      );
      d.ell(x + q, y - 50 + (q ? -3 : 4), 8, 5, "#fff6d8");
    }
    d.line(
      [
        [x - 30, y - 124],
        [x + 30, y - 124],
      ],
      "lit",
      11,
    );
    for (const q of [-30, 30])
      d.line(
        [
          [x + q, y - 124],
          [x + q, y - 40],
        ],
        "mid",
        6,
      );
    d.path(`M${x - 38} ${y - 34}Q${x - 62} ${y - 28} ${x - 66} ${y + 20}`, "none", {
      stroke: "#ff9b3d",
      "stroke-width": 11,
      "stroke-linecap": "round",
    });
    d.path(`M${x - 38} ${y - 34}Q${x - 62} ${y - 28} ${x - 66} ${y + 20}`, "none", {
      stroke: "#ffe9b0",
      "stroke-width": 5,
      "stroke-linecap": "round",
    });
    // casting table: ingots cooling in a row
    d.box(66, 224, 168, 40, 12, { n: "dark" });
    for (let i = 0; i < 7; i++) {
      const c = ["#ffe39a", "#ffb25a", "#e8803a", "#b8653f", "#8d7469", "#93a8b8", "#a9b6c4"][i];
      d.box(74 + i * 22.5, 232, 16, 26, 10, { z: 12, top: c, left: mix(c, "deep", 0.15), right: mix(c, "deep", 0.4) });
    }
    d.heap(330, 62, 54, 56, "#7f8d99", 7, { bits: 14, cols: SCRAP });
    {
      const B = d.box(312, 126, 50, 104, 64, { roof: true, seams: 2, n: "slate" });
      d.winL(B, 18, 34, { n: 2 });
      for (let i = 0; i < 2; i++) d.vent(324, 140 + i * 42, 64, 28, 12);
    }
    for (let i = 0; i < 4; i++)
      for (let j = 0; j < 2; j++) d.box(262 + i * 24, 274 + j * 34, 18, 28, 12, { top: "hi" });
    for (let i = 0; i < 3; i++) d.box(274 + i * 24, 278, 18, 28, 12, { z: 12, top: "edge" });
    d.cabin(60, 300);
    d.crate(176, 318, 26, { mark: "metals" });
    d.crate(210, 318, 26, { mark: "metals" });
  },
];
