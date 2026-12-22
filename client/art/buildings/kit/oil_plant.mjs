/** Oil-fired plant: a boiler house and its turbine hall under tall stacks. */
import { flag, pad2, pylon, scrape, tank, yard } from "./parts.mjs";

/** Its three levels. */
export const oilPlant = [
  (d) => {
    // Generator
    scrape(d);
    const s = d.stack(120, 96, 14, 150, { bands: [0.6, 0.8] });
    d.emits("smoke", s.x, s.t, 0.44);
    const K = d.box(130, 116, 118, 62, 56, { seams: 2, roof: true });
    d.winL(K, 14, 36, { t0: 0.08, t1: 0.46, n: 3, fill: "oil", op: 0.95 });
    for (let k = 0; k < 4; k++) d.winL(K, 12 + k * 7, 15 + k * 7, { t0: 0.56, t1: 0.92, fill: "deep", op: 0.75 });
    d.winR(K, 16, 34, { n: 2 });
    d.vent(192, 132, 56, 28, 12);
    tank(d, 276, 204, 34, 50, "oil");
    d.pipe(
      [
        [262, 222, 6],
        [214, 222, 6],
        [214, 190, 6],
      ],
      8,
      { col: "oil", hi: "#ffd2a8" },
    );
    yard(d, 270, 112, 1, "b");
    d.cabin(82, 220);
    flag(d, 68, 174);
  },
  (d) => {
    // Turbine hall
    pad2(d);
    const s = d.stack(104, 70, 19, 244, { bands: [0.52, 0.66, 0.8] });
    d.emits("smoke", s.x, s.t, 0.58);
    d.beacon(s.x + 23, s.t + 32, 6);
    pylon(d, 316, 68, 170);
    const K = d.box(74, 86, 132, 48, 100, { seams: 3, roof: true });
    d.winR(K, 26, 80, { n: 1, op: 0.3, fill: "oil" });
    d.vent(92, 96, 100, 28, 12);
    d.vent(144, 96, 100, 28, 12);
    const T = d.box(58, 134, 184, 66, 68, { seams: 3, roof: true });
    d.band(T, 47, 59, { t0: 0.05, t1: 0.95 });
    d.winL(T, 12, 38, { n: 9, gap: 0.3 });
    d.winR(T, 12, 38, { n: 3 });
    yard(d, 278, 116, 1, "b");
    d.pipe(
      [
        [244, 186, 8],
        [286, 186, 8],
        [286, 216, 8],
      ],
      10,
      { col: "oil", hi: "#ffd2a8" },
    );
    tank(d, 288, 232, 44, 60, "oil");
    d.cabin(70, 252);
    d.truck(182, 290, "oil");
  },
  (d) => {
    // Twin stacks
    d.pad();
    const s1 = d.stack(96, 44, 21, 320, { bands: [0.5, 0.64, 0.78] }),
      s2 = d.stack(186, 44, 21, 320, { bands: [0.5, 0.64, 0.78] });
    d.emits("smoke", s1.x, s1.t, 0.62);
    d.emits("smoke", s2.x, s2.t, 0.62);
    d.beacon(s1.x + 25, s1.t + 34, 6);
    d.beacon(s2.x + 25, s2.t + 34, 6);
    pylon(d, 344, 60, 210);
    const K = d.box(56, 84, 172, 66, 128, { seams: 4, roof: true });
    d.winR(K, 30, 104, { n: 2, op: 0.3, fill: "oil" });
    for (let i = 0; i < 3; i++) d.vent(72 + i * 50, 100, 128, 30, 13);
    const T = d.box(34, 150, 226, 74, 80, { seams: 3, roof: true });
    d.band(T, 57, 70, { t0: 0.05, t1: 0.95 });
    d.winL(T, 14, 44, { n: 11, gap: 0.3 });
    d.winR(T, 14, 44, { n: 3 });
    {
      const M = d.box(56, 172, 180, 26, 18, { z: 80, top: "lit", left: "mid", right: "dark" });
      d.winL(M, 5, 13, { n: 9, op: 0.9 });
    }
    yard(d, 292, 118, 2, "b");
    d.pipe(
      [
        [262, 206, 8],
        [292, 206, 8],
        [292, 262, 8],
      ],
      10,
      { col: "oil", hi: "#ffd2a8" },
    );
    d.cyl(312, 262, 46, 62, { bands: [0.5] });
    d.hoop(312, 262, 46, 14, 23, "oil");
    d.cyl(258, 316, 46, 62, { bands: [0.5] });
    d.hoop(258, 316, 46, 14, 23, "oil");
    d.cabin(52, 296);
    d.truck(158, 330, "oil");
  },
];
