/** What several of the buildings share: the ground of a young site, its flag, stones, drums and the like. */
import { mix, r, rng } from "./lib.mjs";

/** Level 1 stands on bare ground: a worn patch, the track that made it, four lights. */
export function scrape(
  d,
  a = 190,
  b = 190,
  w = 226,
  lamps = [
    [86, 268],
    [268, 268],
    [292, 118],
    [70, 120],
  ],
) {
  const [x, y] = d.P(a, b);
  d.on("ground", () => {
    d.ell(x, y, w, w * 0.46, "deep", { opacity: 0.32 });
    d.ell(x + 26, y - 6, w * 0.68, w * 0.3, "deep", { opacity: 0.2 });
    d.path(
      `M${r(x + w * 0.5)} ${r(y + w * 0.3)}Q${r(x + w * 0.74)} ${r(y + w * 0.62)} ${r(x + w * 1.24)} ${r(y + w * 0.78)}`,
      "none",
      { stroke: "deep", "stroke-width": 9, opacity: 0.26, "stroke-dasharray": "26 18" },
    );
    d.path(
      `M${r(x + w * 0.42)} ${r(y + w * 0.38)}Q${r(x + w * 0.68)} ${r(y + w * 0.72)} ${r(x + w * 1.18)} ${r(y + w * 0.88)}`,
      "none",
      { stroke: "deep", "stroke-width": 9, opacity: 0.2, "stroke-dasharray": "26 18" },
    );
    for (const [p, q] of lamps) d.lamp(...d.P(p, q), 5.5, 0.85);
  });
}

/** Level 2 stands on a smaller pad than level 3. */
export const pad2 = (d, o = {}) => d.pad({ size: 300, lights: 3, wall: 28, ...o });
/** The pennant: a young site's one coloured surface. Draw it last where it could be crossed. */
export function pennant(d, x, y, h) {
  d.ell(x + 4, y + 2, 11, 5, "#000", { opacity: 0.22 });
  d.line(
    [
      [x, y],
      [x, y - h],
    ],
    "mid",
    8,
  );
  d.line(
    [
      [x - 2, y],
      [x - 2, y - h],
    ],
    "hi",
    2,
    { opacity: 0.5 },
  );
  d.poly(
    [
      [x + 4, y - h + 2],
      [x + 66, y - h + 28],
      [x + 4, y - h + 54],
    ],
    "nation",
    {},
    true,
  );
  d.beacon(x, y - h - 10, 9);
}

export const flag = (d, a, b, h = 168) => pennant(d, ...d.P(a, b), h);

/** A storage tank, a hoop around it in the colour of what it holds. */
export const tank = (d, a, b, rx, h, col) => {
  d.cyl(a, b, rx, h, { bands: [0.5] });
  d.hoop(a, b, rx, h * 0.22, h * 0.22 + 9, col);
};

/** Granite, as the uranium deposit draws it: a lit crown, a shaded right flank, no keyline. */
export function rock(d, x, y, w, h, seed = 1, o = {}) {
  const R = rng(seed),
    c = o.col || "#7b807d",
    n = 10;
  d.castRound(x, y - h * 0.05, w * 0.92, h * 0.8);
  const out = [],
    base = [];
  for (let i = 0; i <= n; i++) {
    const t = i / n,
      g = Math.PI * (1 - t);
    out.push([x + Math.cos(g) * w * (0.94 + R() * 0.12), y - Math.pow(Math.sin(g), 0.72) * h * (0.86 + R() * 0.24)]);
    base.push([x + Math.cos(g) * w, y + Math.sin(g) * w * 0.34 * (0.9 + R() * 0.2)]);
  }
  base.reverse();
  d.poly([...out, ...base.slice(1, -1)], c);
  const m = out.map(([p, q]) => [
    x + (p - x) * 0.62 + w * 0.02,
    y - (y - q) * 0.62 + w * 0.05 + (R() - 0.5) * h * 0.08,
  ]);
  for (let i = 0; i < n; i++) {
    const t = i / n;
    d.poly(
      [out[i], out[i + 1], m[i + 1], m[i]],
      t < 0.42 ? mix(c, "#ffffff", 0.36 - t * 0.35) : mix(c, "#1c2329", (t - 0.38) * 0.72),
    );
  }
  const bb = base.slice().reverse();
  for (let i = 0; i < n; i++) {
    const t = i / n;
    d.poly([m[i], m[i + 1], bb[i + 1], bb[i]], t < 0.36 ? mix(c, "#ffffff", 0.1) : mix(c, "#1c2329", 0.08 + t * 0.52));
  }
  d.poly(m, "none");
  d.line(out.slice(1, 6), "#ffffff", 3, { opacity: 0.22 });
  for (let i = 0; i < (o.cracks ?? 3); i++) {
    const k = 1 + Math.floor(R() * (n - 2));
    d.line([m[k], [(m[k][0] + bb[k][0]) / 2 + (R() - 0.5) * 18, (m[k][1] + bb[k][1]) / 2], bb[k]], "#1c2329", 2.5, {
      opacity: 0.35,
    });
  }
  return { out, base: bb, m };
}

/** Torbernite: flat square green crystals in a spray, over a faint halo. */
export function crystals(d, x, y, s = 1, seed = 3, n = 7) {
  const R = rng(seed);
  d.ell(x, y - 6 * s, 52 * s, 32 * s, "uranium", { opacity: 0.16 });
  d.ell(x, y - 4 * s, 32 * s, 20 * s, "uranium", { opacity: 0.2 });
  const items = Array.from({ length: n }, () => [
    (R() - 0.5) * 58 * s,
    (R() - 0.5) * 24 * s,
    (11 + R() * 12) * s,
    (R() - 0.5) * 0.9,
  ]).sort((p, q) => p[1] - q[1]);
  for (const [dx, dy, k, g] of items) {
    const X = x + dx,
      Y = y + dy,
      c = Math.cos(g),
      q = Math.sin(g),
      T = (u, v) => [X + (u * c - v * q) * k, Y + (u * q + v * c) * k];
    d.poly([T(-0.62, 0.3), T(-0.5, -0.95), T(0.28, -1.2), T(0.5, 0)], "#7fb234");
    d.poly([T(0.28, -1.2), T(0.66, -0.95), T(0.8, 0.15), T(0.5, 0)], "#4d7a1f");
    d.poly([T(-0.5, -0.95), T(0.28, -1.2), T(0.66, -0.95), T(-0.1, -0.74)], "uranium");
    d.line([T(-0.5, -0.9), T(-0.58, 0.1)], "#eefa9a", 2 * s, { opacity: 0.7 });
  }
}

/** A shielded drum: slate, lidded, its ring in the yield's colour. */
export function drum(d, a, b, s = 1, col = "uranium", z = 0) {
  d.cyl(a, b, 13 * s, 26 * s, { z, n: "light", ring: false, bands: [0.5], bw: 2.5 });
  d.hoop(a, b, 13 * s, 9 * s, 14 * s, col, { z });
  const [x, y] = d.P(a, b, z + 26 * s);
  d.ell(x, y, 6 * s, 3.2 * s, col);
}

/** Transformer yard: finned blocks with their bushings. */
export function yard(d, a, b, n = 2, along = "a") {
  const L = n * 46 + 10;
  const [w, l] = along === "a" ? [L, 58] : [58, L];
  d.flat(a - 6, b - 6, w, l, "deep", { opacity: 0.4 });
  for (let i = 0; i < n; i++) {
    const p = along === "a" ? a + i * 46 : a,
      q = along === "a" ? b : b + i * 46;
    d.box(p, q, 36, 40, 34, { n: "slate", ribs: 5 });
    for (const k of [8, 20, 32]) {
      const [x, y] = d.P(p + 18, q + k, 34);
      d.line(
        [
          [x, y],
          [x, y - 17],
        ],
        "hi",
        5,
      );
      d.ell(x, y - 19, 4.5, 4.5, "accent");
    }
  }
}

/** A pylon, its lines leaving the tile to the right. */
export function pylon(d, a, b, h = 230) {
  const [x, y] = d.P(a, b);
  d.castRound(x, y, 24, 120);
  d.lattice(x, y, y - h, 25, 8, 6, 7);
  for (const [k, w] of [
    [14, 52],
    [52, 42],
  ]) {
    d.line(
      [
        [x - w, y - h + k],
        [x + w, y - h + k],
      ],
      "mid",
      7,
    );
    for (const s of [-1, 1])
      d.line(
        [
          [x + s * w, y - h + k],
          [x + s * w, y - h + k + 11],
        ],
        "hi",
        4,
      );
  }
  for (const k of [25, 63])
    d.path(
      `M${x + (k < 40 ? 52 : 42)} ${y - h + k}Q${x + 150} ${y - h + k + 34} ${x + 268} ${y - h + k + 14}`,
      "none",
      { stroke: "deep", "stroke-width": 3, opacity: 0.5 },
    );
  d.beacon(x, y - h - 10, 8);
}
