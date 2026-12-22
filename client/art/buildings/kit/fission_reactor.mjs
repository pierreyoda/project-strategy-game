/** Fission reactor: a cooling tower standing over the open pool its core is lit in. */
import { SL, r } from "./lib.mjs";
import { drum, pad2, pennant, scrape, yard } from "./parts.mjs";

/** The pool: a kerbed drum of lit water with the core standing in it. */
function core(d, a, b, R, h, o = {}) {
  const [x, y] = d.P(a, b),
    k = R / 156,
    w = R * 0.86,
    Y = y - h;
  d.on("ground", () => {
    d.ell(x, y, R * 1.5, R * 1.5 * SL, "accent", { opacity: 0.1 });
    d.ell(x, y, R * 1.3, R * 1.3 * SL, "none", {
      stroke: "accent",
      "stroke-width": 4,
      opacity: 0.35,
      "stroke-dasharray": "22 15",
    });
  });
  d.castRound(x, y, R, h * 1.3);
  d.cyl(a, b, R, h, { sh: false, cap: "open", lip: 0.86, bands: [0.5] });
  d.hoop(a, b, R, h * 0.6, h * 0.6 + 9, "accent", { op: 0.85 });
  d.clip(d.elD(x, Y, w, w * SL), () => {
    d.ell(x, Y, w, w * SL, "#0d2f4a");
    d.ell(x, Y + 16 * k, w, w * SL, "#125a86");
    d.ell(x, Y + 20 * k, w * 0.82, w * 0.82 * SL, "#1f8fc4", { opacity: 0.85 });
    d.ell(x, Y + 22 * k, w * 0.6, w * 0.6 * SL, "accent", { opacity: 0.85 });
    d.ell(x, Y + 22 * k, w * 0.36, w * 0.36 * SL, "#c8f4ff", { opacity: 0.85 });
    const n = o.rods || 2,
      g = o.gap || 15;
    for (let j = -n; j <= n; j++)
      for (let i = -n; i <= n; i++) {
        if (Math.abs(i) + Math.abs(j) > n + (n > 1 ? 1 : 0)) continue;
        const p = x + (i - j) * g * k,
          q = Y + 22 * k + (i + j) * g * 0.53 * k;
        d.line(
          [
            [p, q + 6 * k],
            [p, q - 7 * k],
          ],
          "#1a5a7a",
          10 * k,
        );
        d.line(
          [
            [p, q + 5 * k],
            [p, q - 8 * k],
          ],
          "#eafcff",
          5.5 * k,
        );
        d.ell(p, q - 11 * k, 5 * k, 3 * k, "uranium");
      }
    d.path(`M${r(x - w * 0.7)} ${r(Y + 2)}Q${r(x - w * 0.4)} ${r(Y - 30 * k)} ${r(x)} ${r(Y - 34 * k)}`, "none", {
      stroke: "#fff",
      "stroke-width": 5 * k,
      "stroke-linecap": "round",
      opacity: 0.35,
    });
  });
  for (let i = 0; i < 6; i++)
    d.ell(x, Y - 6 * k - i * 20 * k, w * (0.52 - i * 0.05), w * SL * (0.52 - i * 0.05), "accent", { opacity: 0.075 });
  return { x, y, Y, k };
}

/** A shielding pylon: it stands off the kerb and leans its lamp over the water. */
function arm(d, c, g, R, h) {
  const p = c.x + Math.cos(g) * R,
    q = c.y + Math.sin(g) * R * SL,
    k = h / 214,
    t = [p + (c.x - p) * 0.36, q - h],
    lit = p < c.x;
  d.castRound(p, q, 20 * k, h * 0.55);
  d.poly(
    [
      [p - 20 * k, q],
      [p + 20 * k, q + 4],
      [t[0] + 13 * k, t[1] + 14 * k],
      [t[0] - 13 * k, t[1] + 10 * k],
    ],
    "lit",
  );
  d.poly(
    [
      [p + (lit ? 8 : 2) * k, q + 4],
      [p + 20 * k, q + 4],
      [t[0] + 13 * k, t[1] + 14 * k],
      [t[0] + (lit ? 5 : 1) * k, t[1] + 14 * k],
    ],
    "mid",
  );
  d.line(
    [
      [p - 19 * k, q - 1],
      [t[0] - 12 * k, t[1] + 10 * k],
    ],
    "edge",
    2.5,
    { opacity: 0.7 },
  );
  d.poly(
    [
      [t[0] - 26 * k, t[1] + 12 * k],
      [t[0] + 26 * k, t[1] + 12 * k],
      [t[0] + 18 * k, t[1] - 14 * k],
      [t[0] - 18 * k, t[1] - 14 * k],
    ],
    "hi",
  );
  d.poly(
    [
      [t[0] + 2, t[1] + 12 * k],
      [t[0] + 26 * k, t[1] + 12 * k],
      [t[0] + 18 * k, t[1] - 14 * k],
      [t[0] + 2, t[1] - 14 * k],
    ],
    "lit",
  );
  d.line(
    [
      [t[0] - 24 * k, t[1] + 14 * k],
      [t[0] + 24 * k, t[1] + 14 * k],
    ],
    "accent",
    6 * k,
  );
  d.beacon(t[0], t[1] - 24 * k, 7 * k);
}

/** The tower, its nation-coloured collar, and the core's light on its foot. */
function tower(d, a, b, rb, h, plume) {
  const T = d.cooling(a, b, rb, h),
    [x, y] = d.P(a, b),
    w = rb * 0.607,
    z0 = y - 22 - h * 0.637,
    z1 = z0 - Math.max(15, h * 0.085);
  d.emits("steam", T.x - 6 * plume, T.t + 8, plume);
  d.path(
    `M${r(x - w)} ${r(z0)}A${r(w)} ${r(w * SL)} 0 0 0 ${r(x + w)} ${r(z0)}L${r(x + w * 0.994)} ${r(z1)}A${r(w * 0.994)} ${r(w * SL)} 0 0 1 ${r(x - w * 0.994)} ${r(z1)}Z`,
    "nation",
    {},
    true,
  );
  d.ell(x, y + 6, rb * 0.8, rb * 0.5, "accent", { opacity: 0.12 });
  d.beacon(T.x + T.rT, T.t + 2, 7);
  d.beacon(T.x - T.rT, T.t + 2, 7);
  return T;
}

const HOT = { col: "accent", hi: "#dff7ff" },
  COLD = { col: "lit", hi: "edge" };

/** Its three levels. */
export const fissionReactor = [
  (d) => {
    // Sealed core
    scrape(d);
    const [x, y] = d.P(166, 142),
      R = 60;
    d.on("ground", () => {
      d.ell(x, y, R * 1.62, R * 1.62 * SL, "accent", { opacity: 0.12 });
      d.ell(x, y, R * 1.4, R * 1.4 * SL, "none", {
        stroke: "accent",
        "stroke-width": 3.5,
        opacity: 0.4,
        "stroke-dasharray": "14 10",
      });
    });
    d.cyl(166, 142, R, 36, { cap: "dome", rise: 0.7, bands: [0.4] });
    d.halo(x, y - 30, R + 2, 7, "accent", true);
    {
      const p = [x, y - 36 - R * 0.62];
      d.ell(p[0], p[1] + 6, 19, 10, "deep");
      d.ell(p[0], p[1] + 5, 14, 7, "accent");
      d.ell(p[0], p[1] + 4, 7, 3.4, "#dff7ff");
    }
    d.pipe(
      [
        [222, 142, 9],
        [244, 142, 9],
      ],
      11,
      HOT,
    );
    const c = d.P(272, 146);
    d.cyl(272, 146, 34, 64, { cap: "open", lip: 0.84, bands: [0.3] });
    d.emits("steam", c[0], c[1] - 60, 0.42);
    d.cabin(82, 218);
    drum(d, 232, 212, 1);
    drum(d, 260, 212, 1);
    d.crate(214, 238, 22, { mark: "uranium" });
    pennant(d, ...d.P(68, 172), 168);
  },
  (d) => {
    // Open pool
    pad2(d, { grid: false });
    tower(d, 108, 104, 82, 176, 0.72);
    d.pipe(
      [
        [168, 88, 10],
        [214, 88, 10],
        [214, 150, 10],
      ],
      12,
      HOT,
    );
    const E = d.P(196, 196),
      q = { x: E[0], y: E[1] };
    arm(d, q, -2.62, 108, 138);
    arm(d, q, -0.52, 108, 138);
    core(d, 196, 196, 84, 34, { rods: 2, gap: 15 });
    const H = d.box(262, 68, 64, 88, 54, { seams: 2, roof: true });
    d.winL(H, 14, 32, { n: 3 });
    d.winR(H, 14, 32, { n: 4 });
    d.vent(278, 80, 54, 26, 12);
    d.vent(278, 116, 54, 26, 12);
    d.cabin(58, 256);
    for (const [a, b] of [
      [284, 212],
      [284, 242],
      [284, 272],
    ])
      drum(d, a, b, 1);
  },
  (d) => {
    // Tower and core
    d.pad({ grid: false });
    tower(d, 96, 90, 110, 262, 1.08);
    d.pipe(
      [
        [176, 62, 12],
        [246, 62, 12],
        [246, 150, 12],
      ],
      15,
      HOT,
    );
    d.pipe(
      [
        [62, 176, 12],
        [62, 216, 12],
        [140, 216, 12],
      ],
      13,
      COLD,
    );
    const E = d.P(222, 222),
      q = { x: E[0], y: E[1] };
    arm(d, q, -2.42, 142, 196);
    arm(d, q, -0.72, 142, 196);
    core(d, 222, 222, 116, 42);
    {
      // the refuelling bridge
      const s = d.P(136, 222, 54),
        e = d.P(308, 222, 54);
      d.line([s, e], "deep", 17);
      d.line([s, e], "lit", 12);
      d.line(
        [
          [s[0], s[1] - 4],
          [e[0], e[1] - 4],
        ],
        "edge",
        3.5,
        { opacity: 0.8 },
      );
      const B = d.box(168, 208, 30, 28, 26, { z: 58 });
      d.winL(B, 8, 18, { t0: 0.15, t1: 0.85 });
    }
    arm(d, q, 2.94, 168, 146);
    arm(d, q, 0.2, 168, 146);
    const H = d.box(284, 24, 74, 116, 72, { seams: 3, roof: true });
    d.winL(H, 18, 42, { n: 3 });
    d.winR(H, 18, 42, { n: 6 });
    for (let i = 0; i < 3; i++) d.vent(304, 38 + i * 34, 72, 26, 12);
    d.cabin(14, 290);
    for (let i = 0; i < 4; i++) drum(d, 128 + i * 28, 356, 0.95);
    yard(d, 278, 330, 2, "a");
  },
];
