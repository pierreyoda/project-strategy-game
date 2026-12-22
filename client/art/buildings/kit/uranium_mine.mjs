/** Uranium mine: a portal driven into the granite, whose veins glow with what is dug out of it. */
import { r } from "./lib.mjs";
import { crystals, drum, pad2, pennant, rock, scrape } from "./parts.mjs";

/** Its three levels. */
export const uraniumMine = [
  (d) => {
    // Adit
    scrape(d);
    const [x, y] = d.P(156, 142);
    rock(d, x + 86, y + 22, 58, 62, 21);
    rock(d, x, y + 42, 122, 174, 9, { cracks: 4 });
    crystals(d, x - 62, y - 46, 0.82, 6, 7);
    crystals(d, x + 44, y - 74, 0.66, 12, 6);
    d.path(
      `M${r(x - 74)} ${r(y - 24)}Q${r(x - 34)} ${r(y - 40)} ${r(x - 10)} ${r(y - 74)}T${r(x + 26)} ${r(y - 94)}`,
      "none",
      { stroke: "uranium", "stroke-width": 4.5, "stroke-linecap": "round", opacity: 0.75 },
    );
    const F = d.box(152, 176, 74, 34, 70, { seams: 2 });
    d.winL(F, 0, 54, { t0: 0.16, t1: 0.84, fill: "deep" });
    d.winL(F, 0, 48, { t0: 0.2, t1: 0.8, fill: "uranium", op: 0.34 });
    d.winL(F, 0, 26, { t0: 0.28, t1: 0.72, fill: "uranium", op: 0.4 });
    d.winL(F, 52, 56, { t0: 0.16, t1: 0.84, fill: "uranium" });
    pennant(d, x + 3, y - 124, 96);
    d.cabin(58, 230);
    drum(d, 256, 212, 1);
    drum(d, 284, 212, 1);
    drum(d, 270, 238, 1);
    d.crate(184, 258, 24, { mark: "uranium" });
  },
  (d) => {
    // Portal
    pad2(d, { grid: false });
    const [x, y] = d.P(144, 132);
    rock(d, x + 106, y + 24, 74, 84, 21);
    rock(d, x - 104, y + 32, 74, 88, 14);
    rock(d, x, y + 50, 150, 222, 9, { cracks: 5 });
    crystals(d, x - 78, y - 62, 0.9, 6, 8);
    crystals(d, x + 56, y - 94, 0.74, 12, 7);
    d.path(
      `M${r(x - 96)} ${r(y - 38)}Q${r(x - 48)} ${r(y - 56)} ${r(x - 18)} ${r(y - 98)}T${r(x + 30)} ${r(y - 124)}`,
      "none",
      { stroke: "uranium", "stroke-width": 5, "stroke-linecap": "round", opacity: 0.75 },
    );
    {
      const t = [x + 4, y - 164];
      d.line([t, [t[0], t[1] - 64]], "mid", 7);
      d.line(
        [
          [t[0] - 16, t[1] - 44],
          [t[0] + 16, t[1] - 44],
        ],
        "mid",
        5,
      );
      d.beacon(t[0], t[1] - 73, 9);
    }
    d.lane(194, 336, 194, 224, 36);
    const F = d.box(140, 162, 106, 54, 104, { seams: 3 });
    d.winL(F, 0, 78, { t0: 0.14, t1: 0.86, fill: "deep" });
    d.winL(F, 0, 72, { t0: 0.18, t1: 0.82, fill: "uranium", op: 0.34 });
    d.winL(F, 0, 42, { t0: 0.24, t1: 0.76, fill: "uranium", op: 0.4 });
    d.winL(F, 0, 78, { t0: 0.14, t1: 0.34, fill: "mid" });
    d.winL(F, 0, 78, { t0: 0.33, t1: 0.35, fill: "uranium" });
    d.winL(F, 75, 79, { t0: 0.14, t1: 0.86, fill: "uranium" });
    d.band(F, 86, 98, { t0: 0.14, t1: 0.86 });
    for (const q of [185, 203]) d.line([d.P(q, 220), d.P(q, 336)], "lit", 4, { opacity: 0.9 });
    for (let i = 0; i < 7; i++) d.line([d.P(178, 230 + i * 16), d.P(210, 230 + i * 16)], "dark", 5, { opacity: 0.6 });
    d.box(179, 254, 30, 38, 9, { z: 4, n: "dark" });
    d.cyl(194, 273, 17, 28, { z: 13, sh: false, bands: [0.5], cap: "dome", rise: 0.4 });
    d.hoop(194, 273, 17, 9, 15, "uranium", { z: 13 });
    d.cabin(56, 258);
    for (const [a, b] of [
      [258, 236],
      [288, 236],
      [318, 236],
      [258, 268],
      [288, 268],
    ])
      drum(d, a, b, 1.02);
  },
  (d) => {
    // Portal in the granite
    d.pad({ grid: false });
    const [x, y] = d.P(134, 122);
    rock(d, x + 128, y + 26, 92, 104, 21);
    rock(d, x - 128, y + 40, 96, 118, 14);
    rock(d, x, y + 58, 178, 266, 9, { cracks: 5 });
    crystals(d, x - 92, y - 78, 0.95, 6, 8);
    crystals(d, x + 66, y - 112, 0.8, 12, 7);
    crystals(d, x - 128, y + 26, 0.62, 3, 5);
    d.path(`M${x - 116} ${y - 46}Q${x - 60} ${y - 66} ${x - 24} ${y - 118}T${x + 36} ${y - 150}`, "none", {
      stroke: "uranium",
      "stroke-width": 5,
      "stroke-linecap": "round",
      opacity: 0.75,
    });
    d.path(`M${x - 116} ${y - 46}Q${x - 60} ${y - 66} ${x - 24} ${y - 118}T${x + 36} ${y - 150}`, "none", {
      stroke: "uranium",
      "stroke-width": 16,
      "stroke-linecap": "round",
      opacity: 0.14,
    });
    // the summit's watch mast
    {
      const t = [x + 4, y - 200];
      d.line([t, [t[0], t[1] - 82]], "mid", 8);
      d.line(
        [
          [t[0] - 20, t[1] - 58],
          [t[0] + 20, t[1] - 58],
        ],
        "mid",
        6,
      );
      d.beacon(t[0], t[1] - 92, 10);
    }
    // the portal: a concrete frame, its blast door half open
    d.lane(196, 376, 196, 226, 40);
    const F = d.box(134, 158, 124, 60, 124, { seams: 3 });
    d.winL(F, 0, 96, { t0: 0.14, t1: 0.86, fill: "deep" });
    d.winL(F, 0, 90, { t0: 0.18, t1: 0.82, fill: "uranium", op: 0.34 });
    d.winL(F, 0, 52, { t0: 0.24, t1: 0.76, fill: "uranium", op: 0.4 });
    d.winL(F, 0, 96, { t0: 0.14, t1: 0.34, fill: "mid" });
    d.winL(F, 0, 96, { t0: 0.33, t1: 0.35, fill: "uranium" });
    d.winL(F, 92, 97, { t0: 0.14, t1: 0.86, fill: "uranium" });
    d.band(F, 104, 117, { t0: 0.14, t1: 0.86 });
    d.winR(F, 40, 96, { n: 1, t0: 0.4, t1: 0.6 });
    // rails and cask cars
    for (const q of [186, 206]) d.line([d.P(q, 222), d.P(q, 374)], "lit", 4, { opacity: 0.9 });
    for (let i = 0; i < 9; i++) d.line([d.P(178, 230 + i * 17), d.P(214, 230 + i * 17)], "dark", 5, { opacity: 0.6 });
    for (const q of [246, 294]) {
      d.box(180, q, 32, 40, 9, { z: 4, n: "dark" });
      d.cyl(196, q + 20, 18, 30, { z: 13, sh: false, bands: [0.5], cap: "dome", rise: 0.4 });
      d.hoop(196, q + 20, 18, 9, 15, "uranium", { z: 13 });
    }
    // sorting house and pod
    const S = d.box(278, 176, 84, 116, 70, { seams: 3, roof: true });
    d.winL(S, 18, 36, { n: 4 });
    d.winR(S, 18, 36, { n: 5 });
    d.vent(292, 192, 70);
    d.vent(292, 234, 70);
    d.cabin(30, 296);
    for (let i = 0; i < 3; i++) drum(d, 262 + i * 32, 338, 1.05);
  },
];
