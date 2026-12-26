/**
 * A small isometric drawing library for the outposts: cream walls, steel frames, coral nation paint,
 * cyan glass and dark outlines, as the painted sheets of the buildings have.
 *
 * World axes: `x` runs right and down the screen, `y` left and down, `z` up. A solid shows its top, its
 * left face (towards +y) and its right face (towards +x). Things are drawn in the order they are asked
 * for, so the far ones come first.
 */

export const INK = "#2b3443";
const LINE = 6;

const tone = (top, left, right, edge) => ({ top, left, right, edge });
export const CREAM = tone("#fbf0e0", "#f3e2ca", "#d9c0a2", "#fffaf0");
export const STEEL = tone("#8493a8", "#69788e", "#505e73", "#a9b6c7");
export const DARK = tone("#56647a", "#46536a", "#364154", "#75849b");
export const CORAL = tone("#ff5a41", "#f2452c", "#cb3421", "#ff8a72");
export const AMBER = tone("#ffd45a", "#fcb825", "#d8901a", "#ffe79a");
export const GLASS = tone("#5ff0f7", "#27d3e8", "#1199b8", "#c4fbff");
export const GROUND = tone("#7d8ca2", "#5d6c82", "#4a586d", "#98a6ba");
export const ROCK = tone("#6d7280", "#555b69", "#40454f", "#8b909c");
export const OLIVE = tone("#8fa06a", "#748653", "#5a6a40", "#b2c18c");

const C = 0.866;
const S = 0.5;

export class Scene {
  /** `cx`, `cy`: where the world's origin lands in the frame; `k`: pixels to a world unit. */
  constructor(cx = 555, cy = 700, k = 1) {
    Object.assign(this, { cx, cy, k, out: [] });
  }

  at(x, y, z = 0) {
    return [this.cx + (x - y) * C * this.k, this.cy + ((x + y) * S - z) * this.k];
  }

  points(list) {
    return list
      .map((p) =>
        this.at(...p)
          .map((v) => v.toFixed(1))
          .join(","),
      )
      .join(" ");
  }

  poly(list, fill, { stroke = INK, width = LINE, extra = "" } = {}) {
    this.out.push(
      `<polygon points="${this.points(list)}" fill="${fill}" stroke="${stroke}" stroke-width="${width}" stroke-linejoin="round" ${extra}/>`,
    );
  }

  line(list, stroke, width) {
    this.out.push(
      `<polyline points="${this.points(list)}" fill="none" stroke="${stroke}" stroke-width="${width}" stroke-linejoin="round" stroke-linecap="round"/>`,
    );
  }

  /** A bar: a line with its outline and a lit side. */
  bar(from, to, width = 14, t = STEEL) {
    this.line([from, to], INK, width + LINE * 1.6);
    this.line([from, to], t.left, width);
    this.out.push(
      `<g transform="translate(${-width * 0.22} 0)"><polyline points="${this.points([from, to])}" stroke="${t.edge}" stroke-width="${width * 0.28}" stroke-linecap="round" opacity="0.8"/></g>`,
    );
  }

  /** The soft shadow things throw on the ground, to the lower right. */
  shadow(x, y, r, squash = 1) {
    const [px, py] = this.at(x, y);
    this.out.push(
      `<ellipse cx="${px + r * 0.16}" cy="${py + r * 0.1}" rx="${r * 1.24 * this.k}" ry="${r * 0.72 * squash * this.k}" fill="#1c2430" opacity="0.28"/>`,
    );
  }

  /** A box from its near-top corner's opposite: `x, y, z` is the far bottom corner. */
  box(x, y, z, w, d, h, t = CREAM, { chamfer = 0 } = {}) {
    const [X, Y, Z] = [x + w, y + d, z + h];
    this.poly(
      [
        [x, Y, z],
        [X, Y, z],
        [X, Y, Z],
        [x, Y, Z],
      ],
      t.left,
    );
    this.poly(
      [
        [X, Y, z],
        [X, y, z],
        [X, y, Z],
        [X, Y, Z],
      ],
      t.right,
    );
    this.poly(
      [
        [x, y, Z],
        [X, y, Z],
        [X, Y, Z],
        [x, Y, Z],
      ],
      t.top,
    );
    // the lit rims, then a worn foot
    this.line(
      [
        [x + 5, Y, Z - 5],
        [X, Y, Z - 5],
        [X, y + 5, Z - 5],
      ],
      t.edge,
      5,
    );
    if (chamfer) {
      const i = chamfer;
      this.poly(
        [
          [x + i, y + i, Z],
          [X - i, y + i, Z],
          [X - i, Y - i, Z],
          [x + i, Y - i, Z],
        ],
        t.left,
        {
          width: 3,
          stroke: t.right,
        },
      );
    }
    return this;
  }

  /** Something flat on a box's left face, `u` along it from its left end and `v` up it. */
  onLeft(x, y, z, u, v, w, h, fill, options) {
    this.poly(
      [
        [x + u, y, z + v],
        [x + u + w, y, z + v],
        [x + u + w, y, z + v + h],
        [x + u, y, z + v + h],
      ],
      fill,
      options,
    );
  }

  /** The same on a right face, `u` from its left end: `y` is the near corner. */
  onRight(x, y, z, u, v, w, h, fill, options) {
    this.poly(
      [
        [x, y - u, z + v],
        [x, y - u - w, z + v],
        [x, y - u - w, z + v + h],
        [x, y - u, z + v + h],
      ],
      fill,
      options,
    );
  }

  /** The nation's star, painted on a face: `side` is "left" or "right". */
  star(side, x, y, z, r) {
    const [px, py] = this.at(x, y, z);
    const points = Array.from({ length: 10 }, (_, i) => {
      const a = -Math.PI / 2 + (i * Math.PI) / 5;
      const q = (i % 2 ? 0.42 : 1) * r * this.k;
      return `${(Math.cos(a) * q).toFixed(1)},${(Math.sin(a) * q).toFixed(1)}`;
    }).join(" ");
    const skew = side === "left" ? S : -S;
    this.out.push(`<polygon points="${points}" transform="matrix(${C} ${skew} 0 1 ${px} ${py})" fill="#fffaf2"/>`);
  }

  ring(x, y, z, r, fill, { stroke = INK, width = LINE, extra = "" } = {}) {
    const [px, py] = this.at(x, y, z);
    this.out.push(
      `<ellipse cx="${px}" cy="${py}" rx="${r * 1.2247 * this.k}" ry="${r * 0.7071 * this.k}" fill="${fill}" stroke="${stroke}" stroke-width="${width}" ${extra}/>`,
    );
  }

  /** The side of an upright cylinder, or of a cone cut short when `top` differs. */
  drum(x, y, z, r, h, t = CREAM, { top = r, lid = true, bands = [] } = {}) {
    const [px, py] = this.at(x, y, z);
    const k = this.k;
    const side = (z0, z1, fill, line = LINE) => {
      const r0 = (r + ((top - r) * z0) / h) * 1.2247 * k;
      const r1 = (r + ((top - r) * z1) / h) * 1.2247 * k;
      const q = 0.5774;
      this.out.push(
        `<path d="M${px - r0} ${py - z0 * k}A${r0} ${r0 * q} 0 0 0 ${px + r0} ${py - z0 * k}L${px + r1} ${py - z1 * k}A${r1} ${r1 * q} 0 0 1 ${px - r1} ${py - z1 * k}Z" fill="${fill}" stroke="${INK}" stroke-width="${line}" stroke-linejoin="round"/>`,
      );
    };
    const gradient = (c) => this.across(c);
    side(0, h, gradient(t));
    for (const [z0, z1, c] of bands) side(z0, z1, gradient(c), 3.5);
    if (lid) {
      this.ring(x, y, z + h, top, t.top);
      this.ring(x, y, z + h, top * 0.84, "none", { stroke: t.edge, width: 4 });
    }
    return this;
  }

  /** Light to shade from left to right, for round things. */
  across(t) {
    const id = "g" + [t.edge, t.left, t.right].join("").replaceAll("#", "");
    this.defs ??= new Map();
    this.defs.set(
      id,
      `<linearGradient id="${id}"><stop offset="0" stop-color="${t.left}"/><stop offset="0.22" stop-color="${t.edge}"/><stop offset="0.5" stop-color="${t.left}"/><stop offset="1" stop-color="${t.right}"/></linearGradient>`,
    );
    return `url(#${id})`;
  }

  /** The upper half of a ball standing on `z`. */
  dome(x, y, z, r, t = CREAM, { rise = 0.95, ribs = 0 } = {}) {
    const [px, py] = this.at(x, y, z);
    const a = r * 1.2247 * this.k;
    const b = a * 0.5774;
    const up = a * rise;
    this.out.push(
      `<path d="M${px - a} ${py}A${a} ${b} 0 0 0 ${px + a} ${py}A${a} ${up} 0 0 0 ${px - a} ${py}Z" fill="${this.across(t)}" stroke="${INK}" stroke-width="${LINE}"/>`,
    );
    for (let i = 1; i <= ribs; i++) {
      const u = (i / (ribs + 1)) * 2 - 1;
      const foot = b * Math.sqrt(1 - u * u);
      this.out.push(
        `<path d="M${px} ${py - up * 0.98}Q${px + u * a * 1.15} ${py - up * 0.75} ${px + u * a} ${py + foot}" fill="none" stroke="${t.right}" stroke-width="5"/>`,
      );
    }
    this.out.push(
      `<ellipse cx="${px - a * 0.38}" cy="${py - up * 0.55}" rx="${a * 0.2}" ry="${a * 0.11}" fill="#ffffff" opacity="0.55" transform="rotate(-32 ${px - a * 0.38} ${py - up * 0.55})"/>`,
    );
  }

  /** The cyan ball every mast of the set ends with. */
  beacon(x, y, z, r = 15) {
    const [px, py] = this.at(x, y, z);
    this.out.push(
      `<circle cx="${px}" cy="${py}" r="${r}" fill="${GLASS.left}" stroke="${INK}" stroke-width="5"/><circle cx="${px - r * 0.3}" cy="${py - r * 0.35}" r="${r * 0.32}" fill="#e9feff"/>`,
    );
  }

  /** A mast with its beacon, and the nation's pennant. */
  mast(x, y, z, h, { flag = true, size = 1 } = {}) {
    this.bar([x, y, z], [x, y, z + h], 10);
    if (flag) {
      const [px, py] = this.at(x, y, z + h);
      const w = 92 * size;
      const f = 50 * size;
      this.out.push(
        `<path d="M${px + 6} ${py + 16}l${w} ${f * 0.52}l${-w} ${f * 0.5}z" fill="${CORAL.left}" stroke="${INK}" stroke-width="5" stroke-linejoin="round"/>`,
      );
      const cx = px + 6 + w * 0.3;
      const cy = py + 16 + f * 0.51;
      this.out.push(
        `<path d="M${cx} ${cy - 10 * size}l${3 * size} ${7 * size} ${8 * size} ${1 * size}-${6 * size} ${5 * size} ${2 * size} ${8 * size}-${7 * size}-${4 * size}-${7 * size} ${4 * size} ${2 * size}-${8 * size}-${6 * size}-${5 * size} ${8 * size}-${1 * size}z" fill="#fffaf2"/>`,
      );
    }
    this.beacon(x, y, z + h + 6, 16 * size);
  }

  /** A dish on its arm, looking up and to the left or, with `turn` at -1, to the right. */
  dish(x, y, z, r, turn = 1) {
    const [px, py] = this.at(x, y, z);
    this.out.push(
      `<g transform="translate(${px} ${py}) scale(${turn} 1) rotate(-32)">` +
        `<path d="M${-r} 0A${r} ${r * 0.72} 0 0 0 ${r} 0Z" fill="${this.across(CORAL)}" stroke="${INK}" stroke-width="${LINE}"/>` +
        `<ellipse rx="${r}" ry="${r * 0.36}" fill="${CREAM.left}" stroke="${INK}" stroke-width="${LINE}"/>` +
        `<ellipse rx="${r * 0.74}" ry="${r * 0.24}" cy="2" fill="${CREAM.right}"/>` +
        `<path d="M${-r * 0.5} 0L0 ${-r * 0.62}L${r * 0.5} 0" fill="none" stroke="${INK}" stroke-width="7"/>` +
        `<circle cy="${-r * 0.62}" r="${r * 0.13}" fill="${GLASS.left}" stroke="${INK}" stroke-width="4"/></g>`,
    );
  }

  /** A lattice tower with four legs, narrowing upwards, `n` braces high. */
  lattice(x, y, z, r, h, { top = r * 0.45, n = 3, t = STEEL, width = 15 } = {}) {
    const leg = (i, q) => {
      const at = r + (top - r) * q;
      const [a, b] = [
        [-1, -1],
        [1, -1],
        [1, 1],
        [-1, 1],
      ][i];
      return [x + a * at, y + b * at, z + h * q];
    };
    this.bar(leg(0, 0), leg(0, 1), width, DARK);
    for (const [a, b] of [
      [3, 2],
      [2, 1],
    ]) {
      for (let j = 0; j < n; j++) {
        this.bar(leg(a, j / n), leg(b, (j + 1) / n), width * 0.5, DARK);
        this.bar(leg(b, j / n), leg(a, (j + 1) / n), width * 0.5, t);
        this.bar(leg(a, (j + 1) / n), leg(b, (j + 1) / n), width * 0.5, t);
      }
    }
    for (const i of [1, 3, 2]) this.bar(leg(i, 0), leg(i, 1), width, t);
  }

  /** The paved ground a site stands on, its corners cut. */
  pad(x, y, w, d, { cut = 50, h = 22, t = GROUND } = {}) {
    const [X, Y] = [x + w, y + d];
    const top = [
      [x + cut, y],
      [X - cut, y],
      [X, y + cut],
      [X, Y - cut],
      [X - cut, Y],
      [x + cut, Y],
      [x, Y - cut],
      [x, y + cut],
    ];
    const face = (a, b, fill) =>
      this.poly(
        [
          [...a, 0],
          [...b, 0],
          [...b, h],
          [...a, h],
        ],
        fill,
      );
    const [cx, cy] = [x + w / 2, y + d / 2];
    this.shadow(cx, cy, Math.max(w, d) * 0.54);
    face(top[2], top[3], t.right);
    face(top[3], top[4], t.right);
    face(top[4], top[5], t.left);
    face(top[5], top[6], t.left);
    this.poly(
      top.map((p) => [...p, h]),
      t.top,
    );
    this.poly(
      top.map(([a, b]) => [cx + (a - cx) * 0.93, cy + (b - cy) * 0.93, h]),
      "none",
      { stroke: t.edge, width: 4 },
    );
  }

  /** A round landing pad, its ring dashed in amber and its arrow in cream. */
  landing(x, y, z, r) {
    this.drum(x, y, z, r, 16, STEEL);
    this.ring(x, y, z + 16, r * 0.86, DARK.left, { width: 4 });
    this.ring(x, y, z + 16, r * 0.72, "none", { stroke: AMBER.left, width: 7, extra: 'stroke-dasharray="26 13"' });
    const q = r * 0.42;
    this.poly(
      [
        [x - q, y + q * 0.2, z + 16],
        [x + q, y - q, z + 16],
        [x + q * 0.2, y + q, z + 16],
        [x, y, z + 16],
      ],
      CREAM.left,
      { width: 4 },
    );
    for (const [a, b] of [
      [-1, 0],
      [0, 1],
      [1, 0],
    ])
      this.beacon(x + a * r * 0.98, y + b * r * 0.98, z + 26, 9);
  }

  /** A shipping container, long along `x` or, with `along` at "y", along `y`. */
  container(x, y, z, t = CREAM, { along = "x", long = 110, size = 48 } = {}) {
    const [w, d] = along === "x" ? [long, size] : [size, long];
    this.box(x, y, z, w, d, size, t);
    for (let i = 1; i < 6; i++) {
      const u = (long * i) / 6;
      if (along === "x")
        this.line(
          [
            [x + u, y + d, z + 8],
            [x + u, y + d, z + size - 12],
          ],
          t.right,
          4,
        );
      else
        this.line(
          [
            [x + w, y + d - u, z + 8],
            [x + w, y + d - u, z + size - 12],
          ],
          t.left,
          4,
        );
    }
  }

  crate(x, y, z, size, t = AMBER) {
    this.box(x, y, z, size, size, size * 0.86, t);
    this.onLeft(x, y + size, z, size * 0.4, 0, size * 0.2, size * 0.86, DARK.left, { width: 3 });
    this.onRight(x + size, y + size, z, size * 0.4, 0, size * 0.2, size * 0.86, DARK.right, { width: 3 });
  }

  /** A cargo truck driving down and to the left, along `y`. */
  truck(x, y, z, t = AMBER, load = OLIVE) {
    for (const u of [18, 74, 112]) {
      const [px, py] = this.at(x + 48, y + u, z + 12);
      this.out.push(
        `<ellipse cx="${px}" cy="${py}" rx="13" ry="16" fill="${INK}"/><circle cx="${px}" cy="${py}" r="5" fill="${STEEL.edge}"/>`,
      );
    }
    this.box(x, y, z + 14, 46, 86, 12, DARK);
    this.box(x, y, z + 26, 46, 82, 38, load);
    for (let i = 1; i < 4; i++)
      this.line(
        [
          [x + 46, y + i * 20, z + 30],
          [x + 46, y + i * 20, z + 60],
        ],
        load.left,
        4,
      );
    this.box(x + 2, y + 88, z + 14, 42, 36, 40, t);
    this.onLeft(x + 2, y + 124, z + 14, 6, 18, 30, 15, GLASS.left, { width: 4 });
    this.onRight(x + 44, y + 124, z + 14, 6, 18, 18, 15, GLASS.right, { width: 4 });
  }

  rocks(x, y, z, size, t = ROCK) {
    const [px, py] = this.at(x, y, z);
    const stones = [
      [-0.55, -0.12, 0.42],
      [0.5, -0.1, 0.44],
      [0, -0.42, 0.5],
      [-0.25, 0.12, 0.38],
      [0.28, 0.14, 0.4],
      [-0.75, 0.16, 0.28],
      [0.76, 0.17, 0.26],
    ];
    for (const [a, b, r] of stones) {
      const [cx, cy, q] = [px + a * size, py + b * size, r * size];
      const p = [
        [-1, 0.3],
        [-0.7, -0.55],
        [0.05, -0.9],
        [0.8, -0.5],
        [1, 0.25],
        [0.4, 0.75],
        [-0.5, 0.75],
      ].map(([u, v]) => `${cx + u * q},${cy + v * q * 0.85}`);
      this.out.push(
        `<polygon points="${p.join(" ")}" fill="${t.left}" stroke="${INK}" stroke-width="5" stroke-linejoin="round"/>` +
          `<polygon points="${p[1]} ${p[2]} ${p[3]} ${cx},${cy - q * 0.15}" fill="${t.edge}"/>`,
      );
    }
  }

  /** A gun turret: a round base, a cap and `n` barrels pointing left or, with `turn` at -1, right. */
  gun(x, y, z, r, { n = 2, turn = 1, long = 1.9 } = {}) {
    this.drum(x, y, z, r, r * 0.42, DARK);
    const [px, py] = this.at(x, y, z + r * 0.95);
    for (let i = 0; i < n; i++) {
      const o = (i - (n - 1) / 2) * r * 0.42;
      this.out.push(
        `<g transform="translate(${px} ${py + o}) scale(${turn} 1) rotate(14)"><rect x="${-r * long * 1.2}" y="${-r * 0.15}" width="${r * long * 1.2}" height="${r * 0.3}" rx="4" fill="${STEEL.left}" stroke="${INK}" stroke-width="5"/>` +
          `<rect x="${-r * long * 1.2 - 8}" y="${-r * 0.21}" width="${r * 0.34}" height="${r * 0.42}" rx="4" fill="${DARK.left}" stroke="${INK}" stroke-width="5"/>` +
          `<rect x="${-r * long}" y="${-r * 0.1}" width="${r * long * 0.8}" height="5" fill="${STEEL.edge}"/></g>`,
      );
    }
    this.dome(x, y, z + r * 0.42, r * 0.86, CREAM, { rise: 0.86 });
    this.ring(x, y, z + r * 1.16, r * 0.3, CORAL.left, { width: 4 });
  }

  /** A door: amber, in a steel frame, on the left or the right face. */
  door(side, x, y, z, u, w, h) {
    const on = side === "left" ? this.onLeft : this.onRight;
    on.call(this, x, y, z, u - 6, 0, w + 12, h + 8, STEEL.left, { width: 4 });
    on.call(this, x, y, z, u, 0, w, h, AMBER.left, { width: 4 });
    on.call(this, x, y, z, u + w / 2 - 1.5, 2, 3, h - 4, AMBER.right, { width: 0, stroke: "none" });
  }

  window(side, x, y, z, u, v, w, h) {
    const on = side === "left" ? this.onLeft : this.onRight;
    on.call(this, x, y, z, u, v, w, h, side === "left" ? GLASS.left : GLASS.right, { width: 5 });
    on.call(this, x, y, z, u + 4, v + h * 0.55, w * 0.42, h * 0.28, GLASS.edge, { width: 0, stroke: "none" });
  }

  /** A block of the set: cream walls, a coral band with the star, a vent on the roof. */
  hut(x, y, z, w, d, h, { band = [0.46, 0.34], star = "right", vent = true } = {}) {
    this.box(x, y, z, w, d, h, CREAM, { chamfer: 12 });
    const [v, q] = [h * band[0], h * band[1]];
    this.onLeft(x, y + d, z, 0, v, w, q, CORAL.left, { width: 4 });
    this.onRight(x + w, y + d, z, 0, v, d, q, CORAL.right, { width: 4 });
    if (star === "right") this.star("right", x + w, y + d / 2, z + v + q / 2, q * 0.42);
    if (star === "left") this.star("left", x + w / 2, y + d, z + v + q / 2, q * 0.42);
    if (vent) this.box(x + w * 0.3, y + d * 0.28, z + h, w * 0.3, d * 0.26, 13, STEEL);
  }

  svg() {
    const defs = this.defs ? `<defs>${[...this.defs.values()].join("")}</defs>` : "";
    return `<svg xmlns="http://www.w3.org/2000/svg" width="1110" height="1280" viewBox="0 0 1110 1280">${defs}${this.out.join("")}</svg>`;
  }
}
