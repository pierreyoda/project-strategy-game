/** Farm: glass over green, in rows. Every level adds rows, as the solar plant adds panels. */
import { flag, pad2, scrape, tank } from "./parts.mjs";

/** A glasshouse, its crop in rows under the panes. */
const glasshouse = (d, a, b, w, h, rise, col = "food") =>
  d.gable(a, b, w, 54, h, rise, { glass: () => d.crops(a + 6, b + 5, w - 12, 44, 3, col, { z: 3 }) });

/** Its three levels. */
export const farm = [
  (d) => {
    // First glasshouse
    scrape(d);
    glasshouse(d, 104, 100, 142, 32, 28);
    d.crops(104, 172, 142, 38, 3);
    tank(d, 278, 132, 28, 46, "water");
    d.pipe(
      [
        [278, 158, 5],
        [278, 190, 5],
        [248, 190, 5],
      ],
      7,
    );
    d.cabin(94, 230);
    d.crate(214, 236, 24, { mark: "food" });
    d.crate(244, 232, 22, { mark: "food" });
    flag(d, 76, 190);
  },
  (d) => {
    // Two rows, and a bed ripening
    pad2(d);
    for (const b of [54, 122]) glasshouse(d, 54, b, 206, 34, 30);
    d.crops(54, 190, 142, 44, 3, "credits");
    d.cyl(302, 92, 36, 78, { bands: [0.5], cap: "cone" });
    d.hoop(302, 92, 36, 18, 28, "water");
    d.pipe(
      [
        [302, 124, 7],
        [302, 190, 7],
        [262, 190, 7],
      ],
      9,
    );
    const S = d.box(212, 206, 108, 66, 62, { seams: 3, roof: true });
    d.band(S, 42, 54);
    d.door(S, 0.12, 0.5, 32, "food");
    d.winL(S, 14, 30, { t0: 0.58, t1: 0.9, n: 2 });
    d.winR(S, 14, 30, { n: 3 });
    d.vent(228, 218, 62, 26, 12);
    d.cabin(86, 262);
    d.truck(208, 298, "food");
  },
  (d) => {
    // Rows from edge to edge
    d.pad();
    d.lane(16, 212, 366, 212, 26);
    for (const b of [14, 82, 144]) glasshouse(d, 14, b, 236, 34, 30);
    // the water tower, in the grammar of the pump's
    const [x, y] = d.P(318, 56);
    d.castRound(x, y, 40, 190);
    d.lattice(x, y + 8, y - 118, 34, 24, 3, 9);
    d.ell(x, y - 116, 40, 21, "deep");
    d.cyl(318, 56, 44, 62, { z: 120, sh: false, bands: [0.5], cap: "cone" });
    d.hoop(318, 56, 44, 12, 20, "water", { z: 120 });
    d.beacon(x, y - 212, 9);
    d.pipe(
      [
        [318, 74, 8],
        [318, 200, 8],
      ],
      10,
    );
    const B = d.box(284, 116, 76, 70, 60, { seams: 3, roof: true });
    d.winL(B, 16, 32, { n: 3 });
    d.winR(B, 16, 32, { n: 3 });
    glasshouse(d, 14, 242, 206, 34, 30);
    glasshouse(d, 14, 310, 206, 34, 30, "credits");
    const S = d.box(250, 238, 104, 70, 72, { seams: 3, roof: true });
    d.band(S, 50, 63);
    d.door(S, 0.12, 0.5, 38, "food");
    d.winL(S, 18, 34, { t0: 0.58, t1: 0.9, n: 2 });
    d.winR(S, 18, 34, { n: 3 });
    d.vent(268, 250, 72);
    d.vent(306, 250, 72);
    d.cabin(256, 318);
  },
];
