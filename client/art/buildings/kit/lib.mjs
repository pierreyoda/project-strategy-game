/**
 * Drawing library of the buildings in this folder: the grammar of `../gen.mjs`, extended.
 *
 * Same contract: 1110x1280 frame, hex centre (555, 640), light from the upper left, iso slope 0.53, top faces
 * `hi`, lower-left faces `lit`, lower-right faces `mid`, no outlines, one nation-coloured surface per drawing,
 * which goes to its own white `mark` frame. Modes: `full` (preview), `base` (all but the nation), `mark`.
 *
 * Coordinates are the pad's: `a` runs lower-right, `b` lower-left, both 0 to 380, and `h` goes up.
 *
 * Smoke, steam and flames are not drawn: the map animates them. `emits` notes where each one goes instead.
 */
export const SL = 0.53;
export const PAL = {
  hi: "#bccdda",
  lit: "#93a8b8",
  mid: "#6b7e8e",
  dark: "#3f4c58",
  deep: "#2b353f",
  wallA: "#273039",
  wallB: "#1f272e",
  edge: "#dbe6ee",
  accent: "#3ec6e8",
  nation: "#e85d9a",
  water: "#4d9bf5",
  food: "#6cc35a",
  electricity: "#a68cf7",
  metals: "#a9b6c4",
  oil: "#e08a4a",
  uranium: "#cde34a",
  credits: "#f2c14e",
};
const hex = (c) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
export const mix = (p, q, t) => {
  const [x, y] = [hex(PAL[p] || p), hex(PAL[q] || q)];
  return (
    "#" +
    x
      .map((v, i) =>
        Math.round(v + (y[i] - v) * t)
          .toString(16)
          .padStart(2, "0"),
      )
      .join("")
  );
};
export const r = (n) => Math.round(n * 10) / 10;
export const rng = (seed) => () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const hull = (pts) => {
  const p = [...pts].sort((m, n) => m[0] - n[0] || m[1] - n[1]);
  const cross = (o, m, n) => (m[0] - o[0]) * (n[1] - o[1]) - (m[1] - o[1]) * (n[0] - o[0]);
  const half = (ps) => {
    const h = [];
    for (const q of ps) {
      while (h.length >= 2 && cross(h[h.length - 2], h[h.length - 1], q) <= 0) h.pop();
      h.push(q);
    }
    return h.slice(0, -1);
  };
  return [...half(p), ...half(p.reverse())];
};

export class Draw {
  constructor(mode = "full", id = "x") {
    this.mode = mode;
    this.id = id;
    this.k = 0;
    this.ground = [];
    this.shade = [];
    this.main = [];
    this.to = "main";
    this.o = -152; // the pad's back corner, in the (u, v) of `../gen.mjs`
    /** What the map has to draw over the sprite, in the client's own terms: see `emissions.ts`. */
    this.emissions = [];
  }
  c(k) {
    return PAL[k] || k;
  }
  P(a, b, h = 0) {
    return [555 + a - b, 640 + (a + b + 2 * this.o) * SL - h];
  }
  put(s, nation) {
    if (this.mode === "base" && nation) return;
    if (this.mode === "mark" && !nation) return;
    this[this.to].push(s);
  }
  on(layer, fn) {
    const was = this.to;
    this.to = layer;
    fn();
    this.to = was;
  }
  a(o) {
    return Object.entries(o)
      .filter(([, v]) => v != null)
      .map(([k, v]) => ` ${k}="${typeof v === "number" ? r(v) : v}"`)
      .join("");
  }
  path(d, fill, o = {}, nation = false) {
    if (nation && this.mode === "mark") {
      fill = fill === "none" ? "none" : "#fff";
      o = { ...o, opacity: null, stroke: o.stroke ? "#fff" : null };
    }
    if (o.stroke) o = { ...o, stroke: this.c(o.stroke) };
    this.put(`<path d="${d}" fill="${this.c(fill)}"${this.a(o)}/>`, nation);
  }
  pts(ps, close = true) {
    return ps.map((p, i) => `${i ? "L" : "M"}${r(p[0])} ${r(p[1])}`).join("") + (close ? "Z" : "");
  }
  poly(ps, fill, o, nation) {
    this.path(this.pts(ps), fill, o, nation);
  }
  line(ps, stroke, w, o = {}) {
    this.path(this.pts(ps, false), "none", {
      stroke,
      "stroke-width": w,
      "stroke-linecap": "round",
      "stroke-linejoin": "round",
      ...o,
    });
  }
  ell(x, y, rx, ry, fill, o = {}, nation = false) {
    if (nation && this.mode === "mark") {
      fill = "#fff";
      o = {};
    }
    if (o.stroke) o = { ...o, stroke: this.c(o.stroke) };
    this.put(
      `<ellipse cx="${r(x)}" cy="${r(y)}" rx="${r(rx)}" ry="${r(ry)}" fill="${this.c(fill)}"${this.a(o)}/>`,
      nation,
    );
  }
  clip(d, fn) {
    const id = `${this.id}-c${this.k++}`;
    this.put(`<clipPath id="${id}"><path d="${d}"/></clipPath><g clip-path="url(#${id})">`, false);
    fn();
    this.put(`</g>`, false);
  }
  svg() {
    const s = this.mode === "mark" ? "" : `<g opacity="0.27">${this.shade.join("")}</g>`;
    return `${this.ground.join("\n")}\n${s}\n${this.main.join("\n")}`;
  }

  // ---- ground --------------------------------------------------------------------------------
  /** Graded pad: translucent tint, retaining walls on the two near edges, studs of light along the rim. */
  pad(o = {}) {
    const { size = 380, wall = 32, op = 0.44, lights = 4, grid = true, back = true } = o;
    const m = (380 - size) / 2,
      n = m + size;
    const [T, R, B, L] = [this.P(m, m), this.P(n, m), this.P(n, n), this.P(m, n)];
    this.on("ground", () => {
      this.poly(
        [
          [L[0], L[1] + wall],
          [B[0], B[1] + wall],
          [R[0], R[1] + wall],
          [R[0] + 26, R[1] + wall + 10],
          [B[0] + 12, B[1] + wall + 26],
          [L[0] - 6, L[1] + wall + 8],
        ],
        "#000",
        { opacity: 0.16 },
      );
      this.poly([T, R, B, L], "deep", { opacity: op });
      if (grid)
        for (let i = 1; i < 4; i++) {
          const t = m + (size * i) / 4;
          this.line([this.P(t, m), this.P(t, n)], "deep", 2.5, { opacity: 0.16 });
          this.line([this.P(m, t), this.P(n, t)], "deep", 2.5, { opacity: 0.16 });
        }
      const i = m + 13,
        j = n - 13;
      this.poly([this.P(i, i), this.P(j, i), this.P(j, j), this.P(i, j)], "none", {
        stroke: "lit",
        "stroke-width": 2.5,
        opacity: 0.2,
      });
      this.poly([L, B, [B[0], B[1] + wall], [L[0], L[1] + wall]], "wallA");
      this.poly([B, R, [R[0], R[1] + wall], [B[0], B[1] + wall]], "wallB");
      this.line([L, B], "lit", 4, { opacity: 0.42 });
      this.line([B, R], "mid", 4, { opacity: 0.5 });
      this.line([L, T, R], "mid", 3, { opacity: 0.25 });
      for (let q = 1; q <= lights; q++) {
        const t = m + (size * q) / (lights + 1);
        this.lamp(...this.P(t, n, -wall * 0.45), 5.5, 0.9);
        this.lamp(...this.P(n, t, -wall * 0.45), 5.5, 0.6);
      }
      if (back)
        for (const t of [0.33, 0.67]) {
          this.lamp(...this.P(m + size * t, m), 5, 0.6);
          this.lamp(...this.P(m, m + size * t), 5, 0.6);
        }
    });
  }
  lamp(x, y, rad = 6, o = 0.85) {
    this.ell(x, y, rad * 2, rad * 1.7, "accent", { opacity: o * 0.2 });
    this.ell(x, y, rad, rad * 0.86, "accent", { opacity: o });
  }
  beacon(x, y, rad = 10, col = "accent") {
    this.ell(x, y, rad * 2.3, rad * 2.3, col, { opacity: 0.22 });
    this.ell(x, y, rad, rad, col);
    this.ell(x - rad * 0.25, y - rad * 0.3, rad * 0.35, rad * 0.35, "#fff", { opacity: 0.6 });
  }
  /** A flat rectangle on the ground (or at height h). */
  flat(a, b, w, d, fill, o = {}, h = 0) {
    this.poly([this.P(a, b, h), this.P(a + w, b, h), this.P(a + w, b + d, h), this.P(a, b + d, h)], fill, o);
  }
  /** A lane: a paler strip with a dashed axis. */
  lane(a0, b0, a1, b1, w = 30, o = {}) {
    this.on("ground", () => {
      const along = Math.abs(a1 - a0) > Math.abs(b1 - b0);
      const q = along
        ? [
            [a0, b0 - w / 2],
            [a1, b1 - w / 2],
            [a1, b1 + w / 2],
            [a0, b0 + w / 2],
          ]
        : [
            [a0 - w / 2, b0],
            [a0 + w / 2, b0],
            [a1 + w / 2, b1],
            [a1 - w / 2, b1],
          ];
      this.poly(
        q.map(([a, b]) => this.P(a, b)),
        "mid",
        { opacity: o.op ?? 0.34 },
      );
      this.line([this.P(a0, b0), this.P(a1, b1)], "hi", 3, { opacity: 0.4, "stroke-dasharray": "13 14" });
    });
  }
  castPts(ps, h) {
    const s = Math.min(h * 0.45, 120);
    this.on("shade", () => this.poly(hull([...ps, ...ps.map(([x, y]) => [x + s * 0.92, y + s * 0.36])]), "#000"));
  }
  castRound(x, y, rx, h) {
    const n = 14,
      ps = Array.from({ length: n }, (_, i) => [
        x + Math.cos((i / n) * 6.2832) * rx,
        y + Math.sin((i / n) * 6.2832) * rx * SL,
      ]);
    this.castPts(ps, h);
  }

  // ---- solids --------------------------------------------------------------------------------
  /** A block. `n`: the theme, `light` (default), `dark` or `slate`. Returns its geometry for windows and stacking. */
  box(a, b, w, d, h, o = {}) {
    const z = o.z || 0;
    const T = { light: ["hi", "lit", "mid"], dark: ["mid", "dark", "deep"], slate: ["lit", "mid", "dark"] }[
      o.n || "light"
    ];
    const [top, left, right] = [o.top || T[0], o.left || T[1], o.right || T[2]];
    if (!z && o.sh !== false) this.castPts([this.P(a, b), this.P(a + w, b), this.P(a + w, b + d), this.P(a, b + d)], h);
    const [A, B, C, D] = [
      this.P(a, b, z + h),
      this.P(a + w, b, z + h),
      this.P(a + w, b + d, z + h),
      this.P(a, b + d, z + h),
    ];
    this.poly([D, C, this.P(a + w, b + d, z), this.P(a, b + d, z)], left);
    this.poly([C, B, this.P(a + w, b, z), this.P(a + w, b + d, z)], right);
    this.poly([A, B, C, D], top);
    if (o.roof) {
      const k = o.roof === true ? 9 : o.roof;
      this.flat(a + k, b + k, w - 2 * k, d - 2 * k, right, { opacity: 0.42 }, z + h);
      this.line(
        [this.P(a + k, b + d - k, z + h), this.P(a + k, b + k, z + h), this.P(a + w - k, b + k, z + h)],
        "deep",
        2.5,
        { opacity: 0.3 },
      );
    }
    for (let i = 1; i < (o.seams || 0); i++) {
      const y = z + (h * i) / o.seams;
      this.line([this.P(a, b + d, y), this.P(a + w, b + d, y)], "deep", 2.5, {
        opacity: 0.2,
        "stroke-linecap": "butt",
      });
      this.line([this.P(a + w, b + d, y), this.P(a + w, b, y)], "deep", 2.5, {
        opacity: 0.2,
        "stroke-linecap": "butt",
      });
    }
    for (let i = 1; i < (o.ribs || 0); i++)
      this.line([this.P(a + (w * i) / o.ribs, b + d, z), this.P(a + (w * i) / o.ribs, b + d, z + h)], "deep", 2.5, {
        opacity: 0.18,
        "stroke-linecap": "butt",
      });
    // the edges the light catches
    this.line([D, C], "edge", 2.5, { opacity: 0.6 });
    this.line([C, B], "edge", 2, { opacity: 0.3 });
    // where it meets the ground
    if (!z) this.line([this.P(a, b + d), this.P(a + w, b + d), this.P(a + w, b)], "#000", 3, { opacity: 0.22 });
    return { a, b, w, d, z, h, t: z + h };
  }
  /** Windows on a block's lower-left face, from `t0` to `t1` along it and `h0` to `h1` up it, in `n` panes. */
  winL(B, h0, h1, o = {}) {
    const { t0 = 0.12, t1 = 0.88, n = 1, gap = 0.22, fill = "accent", op = 1, nation = false } = o;
    const s = (t1 - t0) / n;
    for (let i = 0; i < n; i++) {
      const p = B.a + B.w * (t0 + s * i),
        q = B.a + B.w * (t0 + s * (i + (n > 1 ? 1 - gap : 1)));
      this.poly(
        [
          this.P(p, B.b + B.d, B.z + h1),
          this.P(q, B.b + B.d, B.z + h1),
          this.P(q, B.b + B.d, B.z + h0),
          this.P(p, B.b + B.d, B.z + h0),
        ],
        fill,
        { opacity: op === 1 ? null : op },
        nation,
      );
    }
  }
  winR(B, h0, h1, o = {}) {
    const { t0 = 0.14, t1 = 0.82, n = 1, gap = 0.22, fill = "accent", op = 0.42, nation = false } = o;
    const s = (t1 - t0) / n;
    for (let i = 0; i < n; i++) {
      const p = B.b + B.d * (t0 + s * i),
        q = B.b + B.d * (t0 + s * (i + (n > 1 ? 1 - gap : 1)));
      this.poly(
        [
          this.P(B.a + B.w, p, B.z + h1),
          this.P(B.a + B.w, q, B.z + h1),
          this.P(B.a + B.w, q, B.z + h0),
          this.P(B.a + B.w, p, B.z + h0),
        ],
        fill,
        { opacity: op },
        nation,
      );
    }
  }
  /** The nation's band, on the lower-left face: the one surface of the drawing that is the owner's. */
  band(B, h0, h1, o = {}) {
    this.winL(B, h0, h1, { t0: 0.08, t1: 0.92, ...o, fill: "nation", nation: true });
  }
  /** A dark opening on the lower-left face, lit from inside by `glow`. */
  door(B, t0, t1, h, glow = "accent", o = {}) {
    this.winL(B, 0, h, { t0, t1, fill: "deep" });
    if (glow) {
      this.winL(B, 0, h * 0.55, { t0: t0 + 0.015, t1: t1 - 0.015, fill: glow, op: o.op ?? 0.35 });
      this.winL(B, h - 5, h, { t0, t1, fill: glow, op: 0.9 });
    }
  }
  /** Rooftop plant: a small unit with its fan. */
  vent(a, b, z, s = 26, h = 14) {
    const B = this.box(a, b, s, s, h, { z, top: "lit", left: "mid", right: "dark" });
    const p = this.P(a + s / 2, b + s / 2, z + h);
    this.ell(p[0], p[1], s * 0.44, s * 0.44 * SL, "deep");
    this.ell(p[0], p[1], s * 0.16, s * 0.16 * SL, "lit");
    return B;
  }
  /** Upright cylinder; `rx` is its radius on screen. cap: flat, dome, cone, open. */
  cyl(a, b, rx, h, o = {}) {
    const z = o.z || 0,
      [x, y] = this.P(a, b, z),
      ry = rx * SL,
      t = y - h;
    const T = { light: ["hi", "lit", "mid"], dark: ["mid", "dark", "deep"], slate: ["lit", "mid", "dark"] }[
      o.n || "light"
    ];
    const [top, body, shade] = [o.top || T[0], o.body || T[1], o.shade || T[2]];
    if (!z && o.sh !== false) this.castRound(x, y, rx, h);
    const side = (x0, x1, y0, y1) =>
      `M${r(x0)} ${r(t + y0)}L${r(x0)} ${r(y + y0)}A${r(rx)} ${r(ry)} 0 0 0 ${r(x1)} ${r(y + y1)}L${r(x1)} ${r(t + y1)}Z`;
    const at = (k) => ry * Math.sqrt(Math.max(0, 1 - k * k));
    this.path(side(x - rx, x + rx, 0, 0), body);
    this.path(side(x + rx * 0.28, x + rx, at(0.28), 0), shade);
    this.path(side(x - rx * 0.78, x - rx * 0.5, at(0.78), at(0.5)), "edge", { opacity: 0.28 });
    for (const k of o.bands || [])
      this.path(`M${r(x - rx)} ${r(y - h * k)}A${r(rx)} ${r(ry)} 0 0 0 ${r(x + rx)} ${r(y - h * k)}`, "none", {
        stroke: "deep",
        "stroke-width": o.bw || 4,
        opacity: 0.34,
      });
    if (!z)
      this.path(`M${r(x - rx)} ${r(y)}A${r(rx)} ${r(ry)} 0 0 0 ${r(x + rx)} ${r(y)}`, "none", {
        stroke: "#000",
        "stroke-width": 3,
        opacity: 0.22,
      });
    if (o.cap === "dome") {
      const k = rx * (o.rise || 0.62);
      this.path(
        `M${r(x - rx)} ${r(t)}A${r(rx)} ${r(k)} 0 0 1 ${r(x + rx)} ${r(t)}A${r(rx)} ${r(ry)} 0 0 1 ${r(x - rx)} ${r(t)}Z`,
        top,
      );
      this.path(
        `M${r(x + rx * 0.05)} ${r(t - k)}A${r(rx * 0.95)} ${r(k)} 0 0 1 ${r(x + rx)} ${r(t)}A${r(rx)} ${r(ry)} 0 0 1 ${r(x + rx * 0.28)} ${r(t + at(0.28))}Q${r(x + rx * 0.62)} ${r(t - k * 0.4)} ${r(x + rx * 0.05)} ${r(t - k)}Z`,
        body,
        { opacity: 0.75 },
      );
      this.path(
        `M${r(x - rx * 0.72)} ${r(t - k * 0.25)}Q${r(x - rx * 0.55)} ${r(t - k * 0.72)} ${r(x - rx * 0.12)} ${r(t - k * 0.84)}`,
        "none",
        { stroke: "#fff", "stroke-width": Math.max(3, rx * 0.09), "stroke-linecap": "round", opacity: 0.4 },
      );
      return { x, y, t: t - k, top: z + h + k };
    }
    this.ell(x, t, rx, ry, top);
    if (o.cap === "cone") {
      const k = rx * (o.rise || 0.45);
      this.path(
        `M${r(x - rx)} ${r(t)}L${r(x)} ${r(t - k)}L${r(x + rx)} ${r(t)}A${r(rx)} ${r(ry)} 0 0 1 ${r(x - rx)} ${r(t)}Z`,
        top,
      );
      this.path(
        `M${r(x)} ${r(t - k)}L${r(x + rx)} ${r(t)}A${r(rx)} ${r(ry)} 0 0 1 ${r(x + rx * 0.28)} ${r(t + at(0.28))}Z`,
        body,
        { opacity: 0.8 },
      );
      return { x, y, t: t - k, top: z + h + k };
    }
    if (o.cap === "open") {
      const q = o.lip || 0.84;
      this.ell(x, t, rx * q, ry * q, "deep");
      if (o.fill)
        this.clip(this.elD(x, t, rx * q, ry * q), () => {
          this.ell(x, t + rx * 0.14, rx * q, ry * q, o.fill);
          this.ell(x - rx * 0.15, t + rx * 0.1, rx * q * 0.6, ry * q * 0.5, "#fff", { opacity: 0.18 });
        });
      else this.clip(this.elD(x, t, rx * q, ry * q), () => this.ell(x, t + rx * 0.2, rx * q, ry * q, "#11181e"));
    } else {
      this.path(`M${r(x - rx)} ${r(t)}A${r(rx)} ${r(ry)} 0 0 0 ${r(x + rx)} ${r(t)}`, "none", {
        stroke: "edge",
        "stroke-width": 2.5,
        opacity: 0.55,
      });
      if (o.ring !== false && rx > 22)
        this.ell(x, t, rx * 0.72, ry * 0.72, "none", { stroke: "mid", "stroke-width": 2.5, opacity: 0.4 });
    }
    return { x, y, t, top: z + h };
  }
  elD(x, y, rx, ry) {
    return `M${r(x - rx)} ${r(y)}A${r(rx)} ${r(ry)} 0 1 0 ${r(x + rx)} ${r(y)}A${r(rx)} ${r(ry)} 0 1 0 ${r(x - rx)} ${r(y)}Z`;
  }
  /** The front half of a hoop around a cylinder, between two heights; the nation's when asked. */
  hoop(a, b, rx, h0, h1, fill, o = {}, nation = false) {
    const [x, y] = this.P(a, b, o.z || 0),
      ry = rx * SL;
    this.path(
      `M${r(x - rx)} ${r(y - h1)}A${r(rx)} ${r(ry)} 0 0 0 ${r(x + rx)} ${r(y - h1)}L${r(x + rx)} ${r(y - h0)}A${r(rx)} ${r(ry)} 0 0 1 ${r(x - rx)} ${r(y - h0)}Z`,
      fill,
      { opacity: o.op },
      nation,
    );
  }
  /** The city's reactor ring: a hoop of light standing off its vessel. `half` draws the front only. */
  halo(x, y, rx, w = 9, col = "accent", half = false, k = SL) {
    const ry = rx * k,
      d = half ? `M${r(x - rx)} ${r(y)}A${r(rx)} ${r(ry)} 0 0 0 ${r(x + rx)} ${r(y)}` : this.elD(x, y, rx, ry);
    this.path(d, "none", { stroke: col, "stroke-width": w * 2.6, opacity: 0.16 });
    this.path(d, "none", { stroke: col, "stroke-width": w, opacity: 0.92 });
    this.path(d, "none", { stroke: "#fff", "stroke-width": w * 0.26, opacity: 0.55 });
  }
  /** A hyperboloid cooling tower. */
  cooling(a, b, rb, h, o = {}) {
    const [x, y] = this.P(a, b),
      rt = rb * (o.throat || 0.6),
      rT = rb * (o.mouth || 0.68),
      t = y - h;
    this.castRound(x, y, rb * 0.95, h * 0.8);
    const edge = (k, up) =>
      up
        ? `C${r(x + k * rb * 0.8)} ${r(y - h * 0.3)} ${r(x + k * rt)} ${r(y - h * 0.55)} ${r(x + k * rt * 1.01)} ${r(y - h * 0.72)}S${r(x + k * rT * 0.98)} ${r(y - h * 0.94)} ${r(x + k * rT)} ${r(t)}`
        : `C${r(x + k * rT * 0.98)} ${r(y - h * 0.94)} ${r(x + k * rt)} ${r(y - h * 0.86)} ${r(x + k * rt * 1.01)} ${r(y - h * 0.72)}S${r(x + k * rb * 0.8)} ${r(y - h * 0.3)} ${r(x + k * rb)} ${r(y)}`;
    const e = (k) => SL * Math.sqrt(1 - k * k);
    // the intake: legs around a dark gap
    this.path(
      `M${r(x - rb)} ${r(y - 24)}L${r(x - rb)} ${r(y)}A${r(rb)} ${r(rb * SL)} 0 0 0 ${r(x + rb)} ${r(y)}L${r(x + rb)} ${r(y - 24)}Z`,
      "deep",
    );
    for (let i = 0; i <= 12; i++) {
      const k = -0.98 + (i / 12) * 1.96,
        q = rb * e(k);
      this.line(
        [
          [x + rb * k, y + q - 26],
          [x + rb * k + (i % 2 ? 7 : -7), y + q],
        ],
        k > 0.3 ? "mid" : "lit",
        6,
      );
    }
    const Y = y; // the shell stands on the legs
    const lift = 22,
      U = (d) => `<g transform="translate(0 ${-lift})">${d}</g>`;
    const was = this[this.to];
    const buf = [];
    this[this.to] = buf;
    this.path(
      `M${r(x - rb)} ${r(Y)}${edge(-1, true)}A${r(rT)} ${r(rT * SL)} 0 0 0 ${r(x + rT)} ${r(t)}${edge(1, false)}A${r(rb)} ${r(rb * SL)} 0 0 1 ${r(x - rb)} ${r(Y)}Z`,
      "lit",
    );
    const k = 0.3;
    this.path(
      `M${r(x + k * rb)} ${r(Y + rb * e(k))}${edge(k, true)}L${r(x + k * rT)} ${r(t + rT * e(k))}A${r(rT)} ${r(rT * SL)} 0 0 0 ${r(x + rT)} ${r(t)}${edge(1, false)}A${r(rb)} ${r(rb * SL)} 0 0 1 ${r(x + k * rb)} ${r(Y + rb * e(k))}Z`,
      "mid",
    );
    this.path(
      `M${r(x - 0.8 * rb)} ${r(Y + rb * e(0.8))}${edge(-0.8, true)}L${r(x - 0.55 * rT)} ${r(t + rT * e(0.55))}${edge(-0.55, false)}Z`,
      "edge",
      { opacity: 0.26 },
    );
    for (const [q, w] of [
      [0.2, 0.86],
      [0.42, 0.7],
      [0.66, 0.612],
    ])
      this.path(
        `M${r(x - rb * w)} ${r(Y - h * q)}A${r(rb * w)} ${r(rb * w * SL)} 0 0 0 ${r(x + rb * w)} ${r(Y - h * q)}`,
        "none",
        { stroke: "deep", "stroke-width": 3, opacity: 0.16 },
      );
    this.ell(x, t, rT, rT * SL, "hi");
    this.ell(x, t, rT * 0.86, rT * 0.86 * SL, "dark");
    this.clip(this.elD(x, t, rT * 0.86, rT * 0.86 * SL), () =>
      this.ell(x + 4, t + rT * 0.2, rT * 0.84, rT * 0.8 * SL, "#161e25"),
    );
    this[this.to] = was;
    was.push(U(buf.join("")));
    return { x, y, t: t - lift, rT, lift };
  }
  /** Something rising from (x, y), for the map to animate: `smoke`, `steam` or `flame`. */
  emits(effect, x, y, scale) {
    this.emissions.push({ effect, x: Math.round(x), y: Math.round(y), scale });
  }
  /** A tall chimney with hazard-grade banding and a light at its mouth. */
  stack(a, b, rx, h, o = {}) {
    const C = this.cyl(a, b, rx * 1.25, 16, { z: o.z || 0, n: "slate" });
    const S = this.cyl(a, b, rx, h, {
      z: (o.z || 0) + 16,
      sh: false,
      bands: o.bands || [0.55, 0.78],
      bw: rx * 0.55,
      cap: "open",
      lip: 0.72,
      n: o.n,
    });
    if (!o.z) this.castRound(C.x, C.y, rx, h);
    if (o.nation) this.hoop(a, b, rx, 16 + h * 0.84, 16 + h * 0.93, "nation", { z: o.z || 0 }, true);
    if (o.light !== false) this.lamp(S.x - rx * 0.7, S.t + rx * 0.9, 5, 0.95);
    return S;
  }
  // ---- roofs --------------------------------------------------------------------------------
  /** Sawtooth block: `n` north lights glowing along `a`. */
  sawtooth(a, b, w, d, h, rise, n, o = {}) {
    const B = this.box(a, b, w, d, h, { seams: 3, ...o });
    const s = w / n,
      z = B.t;
    for (let i = 0; i < n; i++) {
      const p = a + s * i,
        q = p + s;
      // the glazed upright faces lower-right; the slope climbs to it from the left
      this.poly(
        [this.P(p, b, z), this.P(q, b, z + rise), this.P(q, b + d, z + rise), this.P(p, b + d, z)],
        i % 2 ? "hi" : mix("hi", "edge", 0.4),
      );
      this.poly([this.P(p, b + d, z), this.P(q, b + d, z + rise), this.P(q, b + d, z)], "lit");
      this.poly([this.P(q, b, z + rise), this.P(q, b + d, z + rise), this.P(q, b + d, z), this.P(q, b, z)], "dark");
      this.poly(
        [
          this.P(q, b + 10, z + rise - 7),
          this.P(q, b + d - 10, z + rise - 7),
          this.P(q, b + d - 10, z + 5),
          this.P(q, b + 10, z + 5),
        ],
        o.glow || "accent",
        { opacity: 0.62 },
      );
      for (let k = 1; k < 5; k++)
        this.line([this.P(q, b + (d * k) / 5, z + 5), this.P(q, b + (d * k) / 5, z + rise - 5)], "dark", 3);
      this.line([this.P(p, b + d, z), this.P(q, b + d, z + rise), this.P(q, b, z + rise)], "edge", 3, {
        opacity: 0.75,
      });
    }
    return B;
  }
  // ---- lines and small things ---------------------------------------------------------------
  pipe(ps, w = 11, o = {}) {
    const q = ps.map((p) => this.P(...p));
    if (o.legs)
      for (let i = 0; i < ps.length - 1; i++)
        for (let k = 1; k <= o.legs; k++) {
          const t = k / (o.legs + 1),
            p = ps[i].map((v, j) => v + ((ps[i + 1][j] || 0) - (v || 0)) * t);
          this.line([this.P(...p), this.P(p[0], p[1], 0)], "dark", 5);
        }
    this.line(q, "deep", w + 5);
    this.line(q, o.col || "mid", w);
    this.line(
      q.map(([x, y]) => [x, y - w * 0.24]),
      o.hi || "hi",
      Math.max(2, w * 0.26),
      { opacity: 0.6 },
    );
  }
  /** Lattice tower on the kit's derrick grammar. */
  lattice(x, yb, yt, wb, wt, n = 6, lw = 11, o = {}) {
    const H = yb - yt,
      w = (t) => wb + (wt - wb) * t,
      c = o.col || "mid";
    this.line(
      [
        [x - wb * 0.4, yb - 14],
        [x - wt * 0.4, yt],
        [x + wt * 0.4, yt],
        [x + wb * 0.4, yb - 14],
      ],
      "dark",
      4,
      { opacity: 0.55 },
    );
    for (let i = 0; i < n; i++) {
      const [t0, t1] = [i / n, (i + 1) / n],
        [y0, y1] = [yb - H * t0, yb - H * t1];
      this.line(
        [
          [x - w(t0), y0],
          [x + w(t1), y1],
        ],
        c,
        4.5,
        { opacity: 0.7 },
      );
      this.line(
        [
          [x + w(t0), y0],
          [x - w(t1), y1],
        ],
        c,
        4.5,
        { opacity: 0.7 },
      );
      this.line(
        [
          [x - w(t1), y1],
          [x + w(t1), y1],
        ],
        c,
        7 - i * 0.3,
      );
    }
    this.line(
      [
        [x + wb, yb],
        [x + wt, yt],
      ],
      o.shade || "mid",
      lw,
    );
    this.line(
      [
        [x - wb, yb],
        [x - wt, yt],
      ],
      o.lit || "lit",
      lw,
    );
  }
  mast(a, b, h, arms = [], o = {}) {
    const [x, y] = this.P(a, b, o.z || 0);
    this.line(
      [
        [x, y],
        [x, y - h],
      ],
      "mid",
      o.w || 8,
    );
    this.line(
      [
        [x - 2, y],
        [x - 2, y - h],
      ],
      "hi",
      2,
      { opacity: 0.5 },
    );
    for (const [q, w] of arms)
      this.line(
        [
          [x - w, y - h + q],
          [x + w, y - h + q],
        ],
        "mid",
        6,
      );
    this.beacon(x, y - h - 10, o.r || 9, o.col);
    return [x, y - h];
  }
  /** The foothold's pod, kept from level 1 in every building of the set. */
  cabin(a, b, o = {}) {
    const B = this.box(a, b, 88, 62, 50, { seams: 2 });
    this.winL(B, 20, 35, { t0: 0.14, t1: 0.66, n: 3 });
    this.winL(B, 0, 32, { t0: 0.74, t1: 0.9, fill: "dark" });
    this.winR(B, 20, 34, { t0: 0.2, t1: 0.7 });
    if (o.vent !== false) this.vent(a + 12, b + 14, 50, 24, 10);
    return B;
  }
  crate(a, b, s = 24, o = {}) {
    const B = this.box(a, b, s * (o.l || 1), s, s * 0.8, {
      z: o.z || 0,
      n: o.n,
      top: o.top,
      left: o.left,
      right: o.right,
    });
    this.winL(B, s * 0.32, s * 0.46, { t0: 0.2, t1: 0.7, op: 0.8, fill: o.mark || "accent" });
    return B;
  }
  container(a, b, col, z = 0, along = "a") {
    const [w, d] = along === "a" ? [66, 28] : [28, 66];
    const B = this.box(a, b, w, d, 28, {
      z,
      top: mix(col, "hi", 0.35),
      left: mix(col, "deep", 0.12),
      right: mix(col, "deep", 0.42),
    });
    for (let i = 1; i < 6; i++) {
      const t = i / 6;
      const foot = along === "a" ? [a + w * t, b + d] : [a + w, b + d * t];
      this.line([this.P(...foot, z + 3), this.P(...foot, z + 25)], "deep", 2, { opacity: 0.25 });
    }
    return B;
  }
  truck(a, b, col = "hi", along = "a") {
    const go = along === "a";
    this.castPts(
      [
        this.P(a, b),
        this.P(a + (go ? 46 : 20), b),
        this.P(a + (go ? 46 : 20), b + (go ? 20 : 46)),
        this.P(a, b + (go ? 20 : 46)),
      ],
      20,
    );
    const wheel = (p, q) => {
      const [x, y] = this.P(p, q, 3);
      this.ell(x, y, 5.5, 5, "wallB");
    };
    if (go) {
      this.box(a, b, 30, 20, 17, { z: 5, top: mix(col, "hi", 0.4), left: col, right: mix(col, "deep", 0.4) });
      const C = this.box(a + 32, b, 14, 20, 15, { z: 5 });
      this.winR(C, 6, 12, { t0: 0.15, t1: 0.85, op: 0.8 });
      wheel(a + 7, b + 20);
      wheel(a + 23, b + 20);
      wheel(a + 39, b + 20);
    } else {
      this.box(a, b, 20, 30, 17, {
        z: 5,
        top: mix(col, "hi", 0.4),
        left: mix(col, "deep", 0.1),
        right: mix(col, "deep", 0.4),
      });
      const C = this.box(a, b + 32, 20, 14, 15, { z: 5 });
      this.winL(C, 6, 12, { t0: 0.15, t1: 0.85 });
      wheel(a + 20, b + 7);
      wheel(a + 20, b + 23);
      wheel(a + 20, b + 39);
    }
  }
  /** Loose heap: facets catching the light on the left, shade on the right. */
  heap(a, b, w, h, col, seed = 1, o = {}) {
    const [x, y] = this.P(a, b),
      R = rng(seed),
      n = 9;
    this.castRound(x, y, w * 0.86, h * 0.9);
    const base = [],
      peak = [];
    for (let i = 0; i <= n; i++) {
      const t = i / n,
        k = Math.sin(Math.PI * t);
      base.push([x - w + 2 * w * t, y + w * 0.36 * k]);
      peak.push([x - w + 2 * w * t, y - h * Math.pow(k, 0.8) * (0.82 + R() * 0.3)]);
    }
    const top = peak[Math.floor(n / 2)];
    this.poly([...peak, ...base.reverse()], col);
    base.reverse();
    for (let i = 0; i < n; i++) {
      const t = (i + 0.5) / n,
        mid = [(peak[i][0] + peak[i + 1][0]) / 2, peak[i][1] * 0.45 + base[i][1] * 0.55];
      this.poly(
        [peak[i], peak[i + 1], mid],
        t < 0.45 ? mix(col, "#ffffff", 0.34 - t * 0.4) : mix(col, "deep", (t - 0.4) * 0.75),
      );
      this.poly([peak[i], mid, base[i]], t < 0.5 ? mix(col, "#ffffff", 0.1) : mix(col, "deep", t * 0.5));
      this.poly([base[i], base[i + 1], mid], mix(col, "deep", 0.16 + t * 0.4));
      this.poly([mid, peak[i + 1], base[i + 1]], t < 0.5 ? mix(col, "deep", 0.05) : mix(col, "deep", t * 0.68));
    }
    if (o.bits)
      for (let i = 0; i < o.bits; i++) {
        const t = 0.12 + R() * 0.76,
          k = Math.sin(Math.PI * t),
          px = x - w + 2 * w * t,
          py = y + w * 0.3 * k - h * k * R() * 0.8,
          s = 5 + R() * 9,
          c = o.cols ? o.cols[Math.floor(R() * o.cols.length)] : "hi";
        this.poly(
          [
            [px - s, py],
            [px, py - s * 0.7],
            [px + s, py - s * 0.1],
            [px + s * 0.2, py + s * 0.6],
          ],
          c,
        );
      }
    return { x, y, t: top[1] };
  }
  /** Gabled block, its ridge along `a`. `glass` for a greenhouse over `beds`. */
  gable(a, b, w, d, h, rise, o = {}) {
    const z = o.z || 0,
      m = b + d / 2;
    if (!z) this.castPts([this.P(a, b), this.P(a + w, b), this.P(a + w, b + d), this.P(a, b + d)], h + rise * 0.7);
    const [A, B, C, D] = [
      this.P(a, b, z + h),
      this.P(a + w, b, z + h),
      this.P(a + w, b + d, z + h),
      this.P(a, b + d, z + h),
    ];
    const [R0, R1] = [this.P(a, m, z + h + rise), this.P(a + w, m, z + h + rise)];
    const g = o.glass;
    if (g) {
      this.flat(a, b, w, d, o.floor || mix("deep", "food", 0.35), {}, z);
      g();
    }
    const G = (ps, fill, op) => this.poly(ps, g ? "accent" : fill, { opacity: g ? op : null });
    G([A, B, R1, R0], "hi", 0.16);
    G([D, C, this.P(a + w, b + d, z), this.P(a, b + d, z)], o.left || "lit", 0.26);
    G([C, R1, B, this.P(a + w, b, z), this.P(a + w, b + d, z)], o.right || "mid", 0.36);
    if (g) this.poly([C, R1, B, this.P(a + w, b, z), this.P(a + w, b + d, z)], "deep", { opacity: 0.28 });
    G([D, C, R1, R0], o.roof || mix("hi", "lit", 0.35), 0.34);
    if (g) this.poly([D, C, R1, R0], "#fff", { opacity: 0.1 });
    const n = o.ribs || Math.round(w / 34),
      st = g ? "hi" : "deep",
      op = g ? 0.7 : 0.2;
    for (let i = 0; i <= n; i++) {
      const t = a + (w * i) / n;
      this.line([this.P(t, b + d, z), this.P(t, b + d, z + h), this.P(t, m, z + h + rise)], st, g ? 3 : 2.5, {
        opacity: op,
      });
    }
    if (g) {
      this.line([D, C], "hi", 4, { opacity: 0.85 });
      this.line([this.P(a, b + d, z), this.P(a + w, b + d, z), this.P(a + w, b, z)], "hi", 6);
      this.line([C, B], "lit", 3, { opacity: 0.7 });
      this.line([this.P(a + w, m, z), R1], "lit", 3, { opacity: 0.6 });
      this.line([C, R1, B], "hi", 4, { opacity: 0.8 });
    }
    this.line([R0, R1], "edge", g ? 5 : 4, { opacity: 0.9 });
    if (!g) this.line([D, C], "edge", 2.5, { opacity: 0.45 });
    return { a, b, w, d, z, h, t: z + h };
  }
  tree(x, y, s = 1, seed = 0) {
    const G = ["#2f6b2c", "#3f8a38", "#5bab49", "#86cf6c"];
    this.ell(x + 7 * s, y + 3 * s, 15 * s, 7 * s, "#000", { opacity: 0.22 });
    this.line(
      [
        [x, y],
        [x, y - 10 * s],
      ],
      "#5a4a36",
      4 * s,
    );
    this.ell(x, y - 18 * s, 14 * s, 13 * s, G[0]);
    this.ell(x - 2 * s, y - 21 * s, 11.5 * s, 10.5 * s, G[1]);
    this.ell(x - 4 * s, y - 24 * s, 7.5 * s, 6.5 * s, G[2]);
    if (seed % 2 === 0) this.ell(x - 6 * s, y - 26 * s, 3.4 * s, 2.8 * s, G[3]);
  }
  bush(x, y, s = 1, col = "food") {
    this.ell(x, y, 11 * s, 7 * s, mix(col, "deep", 0.55));
    this.ell(x - 1.5 * s, y - 2.5 * s, 8.5 * s, 5.5 * s, mix(col, "deep", 0.22));
    this.ell(x - 3 * s, y - 4.5 * s, 4.5 * s, 3 * s, mix(col, "#ffffff", 0.22));
  }
  /** Rows of a crop, along `a`. */
  crops(a, b, w, d, n, col = "food", o = {}) {
    const z = o.z || 0;
    this.flat(a, b, w, d, mix(col, "deep", 0.72), {}, z);
    for (let i = 0; i < n; i++) {
      const q = b + (d * (i + 0.5)) / n;
      this.line([this.P(a + 5, q, z), this.P(a + w - 5, q, z)], mix(col, "deep", 0.4), (d / n) * 0.62);
      this.line(
        [this.P(a + 5, q, z + 2.5), this.P(a + w - 5, q, z + 2.5)],
        i % 2 ? col : mix(col, "#ffffff", 0.14),
        (d / n) * 0.34,
        { "stroke-dasharray": `${r((d / n) * 0.5)} ${r((d / n) * 0.62)}` },
      );
    }
  }
}
