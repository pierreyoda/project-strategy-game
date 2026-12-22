/** Workshop: a sawtooth hall, a bay longer at every level, and the goods it turns out. */
import { flag, pad2, scrape } from "./parts.mjs";

/** Its three levels. */
export const workshop = [
  (d) => {
    // One bay
    scrape(d);
    const H = d.sawtooth(142, 78, 96, 104, 56, 38, 1, { glow: "credits" });
    d.door(H, 0.12, 0.6, 38, "credits");
    d.winL(H, 16, 32, { t0: 0.7, t1: 0.9 });
    d.winR(H, 14, 34, { n: 4 });
    d.container(256, 112, "credits");
    d.container(256, 146, "accent");
    d.cabin(78, 224);
    d.crate(210, 222, 26, { mark: "credits" });
    d.crate(242, 216, 22, { mark: "credits" });
    flag(d, 66, 178);
  },
  (d) => {
    // Two bays
    pad2(d);
    d.lane(56, 232, 330, 232, 30);
    const s = d.stack(66, 62, 15, 168, { bands: [0.62, 0.8] });
    d.emits("smoke", s.x, s.t, 0.5);
    const H = d.sawtooth(80, 68, 160, 136, 68, 42, 2, { glow: "credits" });
    d.band(H, 47, 59, { t0: 0.05, t1: 0.95 });
    d.door(H, 0.07, 0.32, 36, "credits");
    d.door(H, 0.38, 0.63, 36, "credits");
    d.winL(H, 16, 34, { t0: 0.7, t1: 0.94, n: 2 });
    d.winR(H, 20, 42, { n: 5 });
    d.container(262, 92, "credits");
    d.container(262, 126, "accent");
    d.container(262, 126, "oil", 28);
    d.container(262, 166, "metals");
    d.truck(206, 220, "credits");
    d.cabin(66, 262);
    d.container(176, 276, "credits");
    d.crate(256, 278, 24, { mark: "credits" });
    d.crate(256, 248, 22, { mark: "credits" });
  },
  (d) => {
    // Sawtooth hall
    d.pad();
    d.lane(20, 268, 366, 268, 34);
    const s = d.stack(38, 34, 17, 218, { bands: [0.62, 0.8] });
    d.emits("smoke", s.x, s.t, 0.58);
    const H = d.sawtooth(56, 46, 232, 174, 82, 44, 4, { glow: "credits" });
    d.band(H, 58, 71, { t0: 0.04, t1: 0.96 });
    for (let i = 0; i < 3; i++) d.door(H, 0.06 + i * 0.2, 0.2 + i * 0.2, 42, "credits");
    d.winL(H, 20, 40, { t0: 0.7, t1: 0.95, n: 4 });
    d.winR(H, 24, 48, { n: 6 });
    d.box(310, 50, 48, 120, 48, { roof: true, seams: 2 });
    d.container(306, 196, "credits");
    d.container(306, 230, "accent");
    d.container(306, 196, "oil", 28);
    d.truck(76, 254, "credits");
    d.truck(196, 254, "hi");
    d.cabin(38, 306);
    d.container(160, 312, "credits");
    d.container(236, 312, "metals");
    d.container(180, 312, "accent", 28);
    for (let i = 0; i < 2; i++) d.crate(320, 300 + i * 30, 24, { mark: "credits" });
  },
];
