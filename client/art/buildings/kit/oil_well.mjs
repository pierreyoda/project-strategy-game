/** Oil well: from a single test well to a field of them, the gas they bring up burnt off at a flare. */
import { r } from "./lib.mjs";
import { flag, pad2, scrape, tank } from "./parts.mjs";

function wellhead(d, a, b, s = 1) {
  const [x, y] = d.P(a, b);
  d.castRound(x, y, 20 * s, 50 * s);
  d.ell(x, y, 30 * s, 16 * s, "#130e0a", { opacity: 0.85 });
  d.path(
    `M${r(x - 22 * s)} ${r(y + 3 * s)}Q${r(x - 4 * s)} ${r(y + 12 * s)} ${r(x + 18 * s)} ${r(y + 5 * s)}`,
    "none",
    { stroke: "oil", "stroke-width": 3.5 * s, "stroke-linecap": "round", opacity: 0.8 },
  );
  d.line(
    [
      [x, y],
      [x, y - 58 * s],
    ],
    "dark",
    15 * s,
  );
  d.line(
    [
      [x, y],
      [x, y - 58 * s],
    ],
    "lit",
    11 * s,
  );
  d.line(
    [
      [x - 3 * s, y - 2],
      [x - 3 * s, y - 56 * s],
    ],
    "edge",
    3 * s,
    { opacity: 0.8 },
  );
  d.line(
    [
      [x - 20 * s, y - 34 * s],
      [x + 20 * s, y - 34 * s],
    ],
    "mid",
    9 * s,
  );
  for (const k of [-20, 20]) d.ell(x + k * s, y - 34 * s, 7 * s, 8 * s, "oil");
  d.ell(x, y - 60 * s, 11 * s, 7 * s, "hi");
  d.line(
    [
      [x - 10 * s, y - 18 * s],
      [x + 10 * s, y - 18 * s],
    ],
    "oil",
    5 * s,
  );
}

function separator(d, a, b, s = 92) {
  const [x0, y0] = d.P(a, b, 34),
    [x1, y1] = d.P(a + s, b, 34);
  d.castPts([d.P(a, b - 14), d.P(a + s, b - 14), d.P(a + s, b + 14), d.P(a, b + 14)], 44);
  for (const q of [a + 14, a + s - 24]) d.box(q, b - 12, 12, 24, 20, { n: "dark", sh: false });
  d.line(
    [
      [x0, y0],
      [x1, y1],
    ],
    "mid",
    44,
  );
  d.line(
    [
      [x0 - 3, y0 - 7],
      [x1 - 3, y1 - 7],
    ],
    "lit",
    28,
  );
  d.line(
    [
      [x0 - 2, y0 - 14],
      [x1 - 6, y1 - 14],
    ],
    "edge",
    6,
    { opacity: 0.8 },
  );
  d.line(
    [
      [x0 + 24, y0 - 8],
      [x0 + 24, y0 + 32],
    ],
    "oil",
    5,
    { opacity: 0.9 },
  );
}

function flare(d, a, b, h, s) {
  const [x, y] = d.P(a, b);
  d.castRound(x, y, 16, h * 0.6);
  if (h > 180) d.lattice(x, y + 4, y - h * 0.5, 24, 11, 3, 7);
  d.line(
    [
      [x, y],
      [x, y - h],
    ],
    "dark",
    13,
  );
  d.line(
    [
      [x, y],
      [x, y - h],
    ],
    "lit",
    9,
  );
  d.line(
    [
      [x - 2.5, y],
      [x - 2.5, y - h],
    ],
    "edge",
    3,
    { opacity: 0.8 },
  );
  d.ell(x, y - h, 14, 8, "deep");
  d.emits("flame", x, y - h - 1, s);
  const g = h * 0.5;
  d.line(
    [
      [x, y - g],
      [x - g * 0.44, y + 12],
    ],
    "dark",
    2.5,
    { opacity: 0.5 },
  );
  d.line(
    [
      [x, y - g],
      [x + g * 0.42, y + 16],
    ],
    "dark",
    2.5,
    { opacity: 0.5 },
  );
}

/** Its three levels. */
export const oilWell = [
  (d) => {
    // Test well
    scrape(d);
    flare(d, 262, 84, 138, 0.86);
    d.pipe(
      [
        [262, 100, 7],
        [262, 160, 7],
        [226, 160, 7],
      ],
      8,
    );
    d.pipe(
      [
        [134, 128, 7],
        [214, 128, 7],
        [214, 158, 7],
      ],
      9,
    );
    wellhead(d, 134, 128, 1.15);
    tank(d, 226, 182, 36, 52, "oil");
    d.cabin(98, 214);
    d.crate(244, 238, 24, { mark: "oil" });
    d.crate(212, 250, 22);
    flag(d, 74, 176);
  },
  (d) => {
    // Well pad
    pad2(d);
    const W = [
      [86, 82],
      [86, 146],
      [86, 210],
    ];
    d.pipe(
      [
        [140, 66, 7],
        [140, 226, 7],
      ],
      12,
    );
    for (const [a, b] of W)
      d.pipe(
        [
          [a, b, 7],
          [140, b, 7],
        ],
        8,
      );
    d.pipe(
      [
        [140, 128, 7],
        [178, 128, 7],
      ],
      12,
    );
    for (const [a, b] of W) wellhead(d, a, b, 1.05);
    flare(d, 286, 66, 232, 1.06);
    separator(d, 178, 128, 86);
    d.pipe(
      [
        [266, 128, 20],
        [296, 128, 20],
        [296, 190, 20],
      ],
      10,
      { legs: 1 },
    );
    tank(d, 288, 208, 44, 58, "oil");
    const B = d.box(134, 218, 100, 68, 62, { seams: 3, roof: true });
    d.band(B, 42, 54);
    d.winL(B, 15, 31, { n: 4 });
    d.winR(B, 15, 31, { n: 2 });
    d.vent(148, 232, 62, 26, 12);
    d.mast(222, 230, 52, [[12, 11]], { z: 62, w: 6, r: 8 });
    d.cabin(238, 268);
    d.truck(62, 262, "oil", "b");
  },
  (d) => {
    // Christmas trees and flare
    d.pad();
    // manifold header
    const wells = [
      [52, 60],
      [52, 128],
      [52, 196],
      [122, 60],
      [122, 128],
      [122, 196],
    ];
    d.pipe(
      [
        [158, 40, 7],
        [158, 236, 7],
      ],
      13,
    );
    for (const [a, b] of wells)
      d.pipe(
        [
          [a, b, 7],
          [158, b, 7],
        ],
        8,
      );
    d.pipe(
      [
        [158, 130, 7],
        [222, 130, 7],
      ],
      13,
    );
    for (const [a, b] of wells) {
      const [x, y] = d.P(a, b);
      d.castRound(x, y, 20, 50);
      d.ell(x, y, 30, 16, "#130e0a", { opacity: 0.85 });
      d.path(`M${x - 22} ${y + 3}Q${x - 4} ${y + 12} ${x + 18} ${y + 5}`, "none", {
        stroke: "oil",
        "stroke-width": 3.5,
        "stroke-linecap": "round",
        opacity: 0.8,
      });
      d.line(
        [
          [x, y],
          [x, y - 58],
        ],
        "dark",
        15,
      );
      d.line(
        [
          [x, y],
          [x, y - 58],
        ],
        "lit",
        11,
      );
      d.line(
        [
          [x - 3, y - 2],
          [x - 3, y - 56],
        ],
        "edge",
        3,
        { opacity: 0.8 },
      );
      d.line(
        [
          [x - 20, y - 34],
          [x + 20, y - 34],
        ],
        "mid",
        9,
      );
      for (const k of [-20, 20]) d.ell(x + k, y - 34, 7, 8, "oil");
      d.ell(x, y - 60, 11, 7, "hi");
      d.line(
        [
          [x - 10, y - 18],
          [x + 10, y - 18],
        ],
        "oil",
        5,
      );
    }
    // horizontal separators
    for (const b of [96, 150]) {
      const s = 92,
        [x0, y0] = d.P(222, b, 34),
        [x1, y1] = d.P(222 + s, b, 34);
      d.castPts([d.P(222, b - 14), d.P(314, b - 14), d.P(314, b + 14), d.P(222, b + 14)], 44);
      for (const q of [240, 296]) d.box(q, b - 12, 12, 24, 20, { n: "dark", sh: false });
      d.line(
        [
          [x0, y0],
          [x1, y1],
        ],
        "mid",
        44,
      );
      d.line(
        [
          [x0 - 3, y0 - 7],
          [x1 - 3, y1 - 7],
        ],
        "lit",
        28,
      );
      d.line(
        [
          [x0 - 2, y0 - 14],
          [x1 - 6, y1 - 14],
        ],
        "edge",
        6,
        { opacity: 0.8 },
      );
      d.line(
        [
          [x0 + 28, y0 - 6],
          [x0 + 28, y0 + 34],
        ],
        "oil",
        5,
        { opacity: 0.9 },
      );
    }
    // flare stack, guyed
    const [fx, fy] = d.P(300, 26),
      h = 330;
    d.castRound(fx, fy, 16, 200);
    d.lattice(fx, fy + 4, fy - 170, 26, 12, 4, 7);
    d.line(
      [
        [fx, fy],
        [fx, fy - h],
      ],
      "dark",
      13,
    );
    d.line(
      [
        [fx, fy],
        [fx, fy - h],
      ],
      "lit",
      9,
    );
    d.line(
      [
        [fx - 2.5, fy],
        [fx - 2.5, fy - h],
      ],
      "edge",
      3,
      { opacity: 0.8 },
    );
    d.ell(fx, fy - h, 14, 8, "deep");
    d.emits("flame", fx, fy - h - 1, 1.25);
    d.line(
      [
        [fx, fy - 170],
        [fx - 76, fy + 14],
      ],
      "dark",
      2.5,
      { opacity: 0.5 },
    );
    d.line(
      [
        [fx, fy - 170],
        [fx + 72, fy + 20],
      ],
      "dark",
      2.5,
      { opacity: 0.5 },
    );
    d.pipe(
      [
        [314, 110, 20],
        [344, 110, 20],
        [344, 230, 20],
      ],
      11,
      { legs: 1 },
    );
    // tanks and control room
    d.cyl(300, 250, 52, 66, { bands: [0.5] });
    d.hoop(300, 250, 52, 16, 24, "oil");
    d.halo(...[d.P(300, 250, 66)].flat(), 30, 4, "oil");
    const B = d.box(116, 262, 118, 82, 76, { seams: 3, roof: true });
    d.band(B, 54, 67);
    d.winL(B, 20, 38, { n: 5 });
    d.winR(B, 20, 38, { n: 3 });
    d.vent(134, 276, 76);
    d.vent(172, 276, 76);
    d.mast(222, 274, 60, [[14, 12]], { z: 76, w: 6, r: 8 });
    d.cabin(260, 312);
    d.truck(34, 296, "oil", "b");
  },
];
