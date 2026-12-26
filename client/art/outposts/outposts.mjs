/** The outposts, two designs of each: `A` and `B`. Every one is a function of its level, from 1. */
import { AMBER, CORAL, CREAM, DARK, GLASS, ROCK, STEEL, Scene } from "./lib.mjs";

/** A steel wall with cream teeth, from one corner to the next. */
const wall = (s, [x0, y0], [x1, y1], h, thick = 26) => {
  const along = x0 !== x1;
  const [x, y] = [Math.min(x0, x1), Math.min(y0, y1)];
  const long = along ? Math.abs(x1 - x0) : Math.abs(y1 - y0);
  const [w, d] = along ? [long, thick] : [thick, long];
  s.box(x, y, 0, w, d, h, STEEL);
  if (along) s.onLeft(x, y + d, 0, 0, h * 0.42, w, h * 0.24, CORAL.left, { width: 4 });
  else s.onRight(x + w, y + d, 0, 0, h * 0.42, d, h * 0.24, CORAL.right, { width: 4 });
  const n = Math.max(2, Math.round(long / 62));
  for (let i = 0; i < n; i++) {
    const u = (long * (i + 0.18)) / n;
    const q = (long / n) * 0.62;
    if (along) s.box(x + u, y, h, q, thick, 20, CREAM);
    else s.box(x, y + u, h, thick, q, 20, CREAM);
  }
};

const bastion = (s, x, y, r, h) =>
  s.drum(x, y, 0, r, h, CREAM, {
    top: r * 0.9,
    bands: [
      [h * 0.52, h * 0.78, CORAL],
      [0, h * 0.16, STEEL],
    ],
  });

export const outposts = {
  fort: {
    title: "Fort",
    levels: 1,
    /** Four bastions and their walls around a keep with a heavy gun. */
    A: () => {
      const s = new Scene(555, 668, 1.12);
      s.pad(-235, -235, 470, 470, { cut: 90 });
      const q = 170;
      bastion(s, -q, -q, 50, 118);
      s.mast(-q, -q, 118, 118);
      wall(s, [-q + 40, -q - 13], [q - 40, -q - 13], 74);
      wall(s, [-q - 13, -q + 40], [-q - 13, q - 40], 74);
      bastion(s, q, -q, 50, 118);
      bastion(s, -q, q, 50, 118);
      s.hut(-78, -78, 22, 156, 156, 104, { band: [0.4, 0.32], vent: false });
      s.window("left", -78, 78, 22, 18, 12, 50, 20);
      s.gun(0, 0, 126, 62, { n: 2 });
      wall(s, [q - 13, -q + 40], [q - 13, q - 40], 74);
      wall(s, [-q + 40, q - 13], [-42, q - 13], 74);
      wall(s, [42, q - 13], [q - 40, q - 13], 74);
      s.box(-42, q - 16, 0, 84, 32, 96, CREAM);
      s.door("left", -42, q + 16, 0, 20, 44, 58);
      bastion(s, q, q, 54, 124);
      s.gun(q, q, 124, 30, { n: 1, turn: -1 });
      return s;
    },
    /** A low round redoubt: a thick sloping ring, gun slits, and one great dome with its barrels. */
    B: () => {
      const s = new Scene(555, 690, 1.12);
      s.shadow(0, 0, 252);
      s.drum(0, 0, 0, 262, 30, STEEL);
      s.drum(0, 0, 30, 226, 82, CREAM, { top: 186, bands: [[44, 66, CORAL]] });
      for (const a of [18, 45, 72, 108, 135, 162]) {
        const t = ((a - 45) * Math.PI) / 180;
        const [x, y] = [Math.cos(t) * 218, Math.sin(t) * 218];
        const [px, py] = s.at(x, y, 52);
        s.out.push(
          `<rect x="${px - 24}" y="${py - 9}" width="48" height="17" rx="5" fill="${DARK.right}" stroke="#2b3443" stroke-width="5"/><rect x="${px - 16}" y="${py - 4}" width="32" height="5" fill="${GLASS.left}"/>`,
        );
      }
      s.ring(0, 0, 112, 158, DARK.left);
      for (const [x, y] of [
        [-128, -30],
        [-30, -128],
      ])
        s.gun(x, y, 112, 32, { n: 1, turn: x < y ? 1 : -1 });
      s.mast(-70, -70, 112, 210);
      s.drum(0, 0, 112, 112, 38, STEEL, { lid: false });
      s.gun(0, 0, 132, 92, { n: 3, long: 1.75 });
      for (const a of [-10, 100]) {
        const t = (a * Math.PI) / 180;
        s.gun(Math.cos(t) * 146, Math.sin(t) * 146, 108, 30, { n: 1, turn: a > 45 ? 1 : -1 });
      }
      s.box(132, 132, 30, 52, 52, 64, CREAM);
      s.door("left", 132, 184, 30, 11, 30, 42);
      s.beacon(158, 158, 108, 12);
      return s;
    },
  },

  extraction_node: {
    title: "Extraction node",
    levels: 1,
    /** A yard for the mines around it: a loading crane over an ore bay, tanks, and the crew's hut. */
    A: () => {
      const s = new Scene(540, 712, 1.14);
      s.pad(-205, -205, 410, 410, { cut: 70 });
      for (const [y, h] of [
        [-128, 104],
        [-24, 84],
      ]) {
        s.drum(-138, y, 22, 44, h, CREAM, { bands: [[h * 0.4, h * 0.68, CORAL]] });
        s.dome(-138, y, 22 + h, 44, CREAM, { rise: 0.6 });
      }
      s.hut(-30, -180, 22, 150, 104, 104);
      s.window("left", -30, -76, 22, 14, 60, 52, 24);
      s.door("left", -30, -76, 22, 88, 40, 46);
      s.mast(-10, -165, 126, 118);
      // the ore bay, and the crane that loads it
      s.box(-40, 28, 22, 190, 142, 16, DARK);
      s.rocks(54, 100, 40, 78);
      s.lattice(-108, 104, 22, 26, 228, { top: 18, n: 4, width: 11, t: AMBER });
      s.box(-134, 78, 248, 52, 52, 36, CREAM);
      s.window("left", -134, 130, 248, 8, 9, 34, 16);
      s.bar([-108, 104, 288], [-108, 104, 334], 9, STEEL);
      s.bar([-108, 104, 292], [84, 100, 292], 15, AMBER);
      s.bar([-108, 104, 334], [36, 100, 296], 6, STEEL);
      s.line(
        [
          [62, 100, 288],
          [62, 100, 156],
        ],
        "#2b3443",
        6,
      );
      s.box(41, 79, 118, 42, 42, 34, STEEL);
      s.crate(150, -40, 22, 40);
      s.crate(152, 14, 22, 34, STEEL);
      s.beacon(192, 118, 34, 11);
      s.beacon(-118, 192, 34, 11);
      return s;
    },
    /** Silos fed by a conveyor, with a truck taking the load away. */
    B: () => {
      const s = new Scene(560, 712, 1.14);
      s.pad(-215, -200, 430, 400, { cut: 64 });
      for (const [x, y, h] of [
        [-120, -120, 176],
        [-10, -130, 198],
      ]) {
        s.drum(x, y, 22, 54, h, CREAM, {
          bands: [
            [h * 0.6, h * 0.8, CORAL],
            [0, 16, STEEL],
            [h * 0.3, h * 0.33, STEEL],
          ],
        });
        s.dome(x, y, 22 + h, 54, STEEL, { rise: 0.55 });
      }
      s.bar([-120, -120, 236], [-10, -130, 252], 12, AMBER);
      s.mast(-10, -130, 252, 74);
      s.hut(92, -168, 22, 100, 120, 84, { star: "right" });
      s.window("left", 92, -48, 22, 12, 46, 40, 20);
      s.door("left", 92, -48, 22, 60, 28, 38);
      // the conveyor climbs from the ore to the silos
      s.rocks(-96, 142, 26, 80);
      const deck = (y, z, w = 25) => [
        [-122 - w, y, z],
        [-122 + w, y, z],
      ];
      s.bar([-122, 24, 22], [-122, 24, 108], 12);
      const [a, b] = deck(118, 48);
      const [c, d] = deck(-66, 178);
      s.poly([a, b, d, c], DARK.left);
      s.poly([b, d, [d[0], d[1], d[2] - 20], [b[0], b[1], b[2] - 20]], AMBER.left);
      for (let i = 0; i < 7; i++) {
        const t = (i + 0.4) / 7;
        const [px, py] = s.at(-122, 118 - 184 * t, 56 + 130 * t);
        s.out.push(
          `<ellipse cx="${px}" cy="${py}" rx="17" ry="13" fill="${ROCK.left}" stroke="#2b3443" stroke-width="4"/><ellipse cx="${px - 4}" cy="${py - 4}" rx="7" ry="4" fill="${ROCK.edge}"/>`,
        );
      }
      s.truck(72, 34, 22, AMBER, ROCK);
      s.rocks(94, 74, 92, 30);
      s.crate(156, 20, 22, 36);
      s.beacon(200, 122, 34, 11);
      s.beacon(-24, 188, 34, 11);
      return s;
    },
  },

  observation_post: {
    title: "Observation post",
    levels: 1,
    /** A cabin on a tall lattice, glass all around, with a dish over it. */
    A: () => {
      const s = new Scene(545, 836, 1.16);
      s.pad(-120, -120, 240, 240, { cut: 46, h: 18 });
      s.lattice(0, 0, 18, 78, 300, { top: 44, n: 4, width: 15 });
      s.box(-74, -74, 318, 148, 148, 14, DARK);
      s.box(-58, -58, 332, 116, 116, 78, CREAM);
      s.window("left", -58, 58, 332, 8, 30, 100, 32);
      s.window("right", 58, 58, 332, 8, 30, 100, 32);
      for (const u of [36, 74]) {
        s.onLeft(-58, 58, 332, u, 30, 5, 32, CREAM.left, { width: 3 });
        s.onRight(58, 58, 332, u, 30, 5, 32, CREAM.right, { width: 3 });
      }
      s.onLeft(-58, 58, 332, 0, 4, 116, 18, CORAL.left, { width: 4 });
      s.onRight(58, 58, 332, 0, 4, 116, 18, CORAL.right, { width: 4 });
      s.box(-68, -68, 410, 136, 136, 14, STEEL);
      s.mast(-46, -40, 424, 92);
      s.bar([22, 22, 424], [22, 22, 456], 14);
      s.dish(22, 22, 472, 62);
      s.crate(52, 34, 18, 34);
      s.box(-96, 40, 18, 60, 52, 44, CREAM);
      s.door("left", -96, 92, 18, 17, 24, 30);
      return s;
    },
    /** A stout round tower under a sensor dome, with a gallery and a dish at its foot. */
    B: () => {
      const s = new Scene(545, 800, 1.16);
      s.pad(-150, -150, 300, 300, { cut: 58, h: 18 });
      s.hut(34, -132, 18, 84, 86, 66, { star: null });
      s.door("right", 118, -46, 18, 26, 26, 32);
      s.drum(0, 0, 18, 74, 214, CREAM, {
        top: 56,
        bands: [
          [128, 166, CORAL],
          [0, 20, STEEL],
        ],
      });
      s.drum(0, 0, 232, 88, 16, STEEL);
      s.drum(0, 0, 248, 72, 46, GLASS, { lid: false, bands: [[0, 8, CREAM]] });
      for (const a of [-20, 10, 45, 80, 110]) {
        const t = (a * Math.PI) / 180;
        s.bar([Math.cos(t) * 72, Math.sin(t) * 72, 250], [Math.cos(t) * 72, Math.sin(t) * 72, 292], 6, CREAM);
      }
      s.drum(0, 0, 294, 80, 12, STEEL);
      s.dome(0, 0, 306, 68, CREAM, { ribs: 3 });
      s.mast(0, 0, 382, 62);
      s.door("left", -22, 72, 18, 4, 34, 48);
      s.drum(104, 62, 18, 24, 40, STEEL);
      s.dish(104, 62, 82, 46, -1);
      s.beacon(-74, 138, 30, 11);
      return s;
    },
  },

  logistics_node: {
    title: "Logistics node",
    levels: 3,
    /** A depot by the road: stores, containers and trucks, more of each as it grows. */
    A: (level) => {
      const s = new Scene(550, [724, 712, 706][level - 1], [1.2, 1.12, 1.1][level - 1]);
      const half = [170, 215, 246][level - 1];
      s.pad(-half, -half, half * 2, half * 2, { cut: half * 0.32 });
      const store = (x, y, w, d, h) => {
        s.box(x, y, 22, w, d, h, CREAM);
        // a pitched steel roof, its ridge along x
        const [X, Y, Z] = [x + w, y + d, 22 + h];
        const m = y + d / 2;
        s.poly(
          [
            [x - 8, y - 8, Z],
            [X + 8, y - 8, Z],
            [X + 8, m, Z + 40],
            [x - 8, m, Z + 40],
          ],
          STEEL.right,
        );
        s.poly(
          [
            [X, y, Z],
            [X, Y, Z],
            [X, m, Z + 38],
          ],
          CREAM.right,
        );
        s.poly(
          [
            [x - 8, Y + 8, Z - 4],
            [X + 8, Y + 8, Z - 4],
            [X + 8, m, Z + 40],
            [x - 8, m, Z + 40],
          ],
          STEEL.top,
        );
        s.poly(
          [
            [x + w * 0.3, Y + 8, Z - 4],
            [x + w * 0.62, Y + 8, Z - 4],
            [x + w * 0.62, m, Z + 40],
            [x + w * 0.3, m, Z + 40],
          ],
          CORAL.left,
          { width: 4 },
        );
        s.onRight(X, Y, 22, d * 0.2, 0, d * 0.6, h * 0.7, AMBER.right, { width: 5 });
        for (let i = 1; i < 4; i++)
          s.line(
            [
              [X, Y - d * 0.22, 22 + h * 0.7 * (i / 4)],
              [X, Y - d * 0.78, 22 + h * 0.7 * (i / 4)],
            ],
            "#a96f12",
            4,
          );
        s.window("left", x, Y, 22, 14, h * 0.36, w * 0.32, h * 0.26);
        s.window("left", x, Y, 22, w * 0.56, h * 0.36, w * 0.32, h * 0.26);
      };
      if (level === 1) {
        store(-128, -128, 170, 130, 78);
        s.mast(72, -128, 22, 220);
        s.container(-130, 46, 22, CREAM, { along: "x" });
        s.container(-118, 50, 70, CORAL, { along: "x", long: 92 });
        s.truck(66, -16, 22);
        s.crate(-4, 96, 22, 36);
        return s;
      }
      if (level === 2) {
        store(-176, -178, 200, 132, 84);
        s.lattice(120, -140, 22, 34, 200, { n: 3, width: 11 });
        s.mast(112, -148, 222, 92);
        s.dish(132, -128, 250, 42, -1);
        s.container(-184, 4, 22, STEEL, { along: "x" });
        s.container(-184, 60, 22, CREAM, { along: "x" });
        s.container(-172, 34, 70, CORAL, { along: "x" });
        s.container(-180, 120, 22, AMBER, { along: "x", long: 92 });
        s.landing(62, 112, 22, 74);
        s.truck(-32, -20, 22);
        s.truck(142, -54, 22, AMBER, CREAM);
        s.crate(164, 60, 22, 34);
        return s;
      }
      store(-212, -216, 176, 124, 92);
      store(4, -216, 176, 124, 92);
      s.lattice(-12, -78, 22, 32, 262, { n: 4, width: 11 });
      s.box(-52, -118, 284, 80, 80, 54, CREAM);
      s.window("left", -52, -38, 284, 8, 18, 64, 24);
      s.window("right", 28, -38, 284, 8, 18, 64, 24);
      s.box(-60, -126, 338, 96, 96, 12, STEEL);
      s.mast(-34, -96, 350, 72);
      s.dish(8, -58, 380, 40, -1);
      s.container(-220, -26, 22, STEEL, { along: "x" });
      s.container(-220, 30, 22, CREAM, { along: "x" });
      s.container(-210, 2, 70, CORAL, { along: "x" });
      s.container(-220, 86, 22, AMBER, { along: "x" });
      s.container(-214, 60, 70, CREAM, { along: "x" });
      s.container(-206, 32, 118, STEEL, { along: "x", long: 92 });
      s.drum(196, -48, 22, 32, 66, CREAM, { bands: [[24, 44, CORAL]] });
      s.dome(196, -48, 88, 32, CREAM, { rise: 0.6 });
      s.landing(78, 136, 22, 86);
      s.truck(-76, 26, 22);
      s.truck(66, -62, 22, AMBER, CREAM);
      s.truck(176, 10, 22);
      s.crate(-92, 176, 22, 34);
      s.crate(-128, 180, 22, 30, STEEL);
      return s;
    },
    /** An airhead: the landing pad first, then a control tower and hangars around it. */
    B: (level) => {
      const s = new Scene(550, [716, 712, 712][level - 1], [1.2, 1.12, 1.1][level - 1]);
      const r = [196, 238, 268][level - 1];
      s.shadow(0, 0, r * 0.95);
      s.drum(0, 0, 0, r, 22, STEEL, { bands: [[5, 16, DARK]] });
      const hangar = (x, y, w, d) => {
        // a half-barrel, its open end towards the viewer
        const n = 9;
        const arc = (yy) =>
          Array.from({ length: n + 1 }, (_, i) => {
            const a = Math.PI - (i * Math.PI) / n;
            return [x + w / 2 + (Math.cos(a) * w) / 2, yy, 22 + Math.sin(a) * w * 0.52];
          });
        const [far, near] = [arc(y), arc(y + d)];
        for (let i = 0; i < n; i++) {
          const c = i >= 2 && i < 4 ? CORAL.left : i < 5 ? CREAM.top : i < 7 ? CREAM.left : CREAM.right;
          s.poly([far[i], far[i + 1], near[i + 1], near[i]], c, { width: 2.5, stroke: CREAM.right });
        }
        s.poly([far[n], near[n], ...near.slice(0, n).reverse(), far[0], ...far.slice(1, n)], "none");
        s.poly(near, CREAM.left);
        const inner = near.map(([a, b, c]) => [x + w / 2 + (a - x - w / 2) * 0.76, b, 22 + (c - 22) * 0.76]);
        s.poly(inner, AMBER.left, { width: 5 });
        for (const i of [1, 2, 3]) s.line([inner[i], inner[n - i]], AMBER.right, 5);
      };
      const control = (x, y, h) => {
        s.drum(x, y, 22, 34, h, CREAM, { top: 26, bands: [[h * 0.52, h * 0.72, CORAL]] });
        s.drum(x, y, 22 + h, 34, 32, GLASS, { top: 46, lid: false });
        s.drum(x, y, 54 + h, 50, 12, CREAM);
        s.mast(x, y, 66 + h, 66);
      };
      if (level === 1) {
        control(-104, -92, 108);
        s.landing(34, 40, 22, 98);
        s.container(-164, 30, 22, CREAM, { along: "y", long: 86 });
        s.container(24, -154, 22, CORAL, { along: "x", long: 92 });
        s.crate(-92, 118, 22, 36);
        s.crate(-54, 136, 22, 30, STEEL);
        return s;
      }
      if (level === 2) {
        control(-132, -128, 164);
        hangar(-32, -190, 128, 116);
        s.container(-206, 8, 22, STEEL, { along: "y", long: 92 });
        s.container(-152, 12, 22, CREAM, { along: "y", long: 92 });
        s.container(-180, 14, 70, CORAL, { along: "y", long: 84 });
        s.landing(62, 74, 22, 104);
        s.truck(134, -86, 22);
        s.crate(-94, 150, 22, 36);
        s.crate(-50, 172, 22, 30, STEEL);
        return s;
      }
      hangar(-126, -224, 128, 120);
      hangar(30, -210, 128, 120);
      control(-176, -112, 226);
      s.dish(-104, -48, 92, 42);
      s.container(-236, 22, 22, STEEL, { along: "y", long: 92 });
      s.container(-182, 26, 22, CREAM, { along: "y", long: 92 });
      s.container(-210, 28, 70, CORAL, { along: "y", long: 84 });
      s.landing(106, 14, 22, 82);
      s.landing(-52, 130, 22, 82);
      s.truck(-86, -46, 22, AMBER, CREAM);
      s.truck(186, -96, 22);
      s.crate(98, 142, 22, 38);
      s.crate(140, 116, 22, 32, STEEL);
      s.crate(106, 150, 55, 26, CORAL);
      return s;
    },
  },
};
