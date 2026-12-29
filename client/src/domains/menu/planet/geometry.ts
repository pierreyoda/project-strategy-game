import { random } from "../random";
type Vec = number[];
const { sqrt, min, max, sin, cos, abs, atan2 } = Math,
  T = 2 * Math.PI;
// Geodesic dual: each shared icosphere vertex becomes a tile.
const add = (a: Vec, b: Vec) => a.map((x, i) => x + b[i]),
  sub = (a: Vec, b: Vec) => a.map((x, i) => x - b[i]),
  mul = (a: Vec, d: number) => a.map((x) => x * d),
  unit = (a: Vec) => mul(a, 1 / Math.hypot(...a)),
  cross = (a: Vec, b: Vec) => a.map((_, i) => a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3]),
  dp = (a: Vec, b: Vec) => a.reduce((s, x, i) => s + x * b[i], 0),
  mix = (a: Vec, b: Vec, d: number) => add(mul(a, 1 - d), mul(b, d)),
  rgb = (s: string) => [0, 2, 4].map((i) => parseInt(s.slice(i, i + 2), 16) / 255);
function cells() {
  const g = (1 + sqrt(5)) / 2,
    points = [
      [-1, g, 0],
      [1, g, 0],
      [-1, -g, 0],
      [1, -g, 0],
      [0, -1, g],
      [0, 1, g],
      [0, -1, -g],
      [0, 1, -g],
      [g, 0, -1],
      [g, 0, 1],
      [-g, 0, -1],
      [-g, 0, 1],
    ].map(unit);
  let faces = [
    [0, 11, 5],
    [0, 5, 1],
    [0, 1, 7],
    [0, 7, 10],
    [0, 10, 11],
    [1, 5, 9],
    [5, 11, 4],
    [11, 10, 2],
    [10, 7, 6],
    [7, 1, 8],
    [3, 9, 4],
    [3, 4, 2],
    [3, 2, 6],
    [3, 6, 8],
    [3, 8, 9],
    [4, 9, 5],
    [2, 4, 11],
    [6, 2, 10],
    [8, 6, 7],
    [9, 8, 1],
  ];
  for (let k = 0; k < 4; k++) {
    const midpoints = new Map<number, number>(),
      mid = (i: number, j: number) => {
        const key = min(i, j) * 10000 + max(i, j);
        if (!midpoints.has(key)) midpoints.set(key, points.push(unit(add(points[i], points[j]))) - 1);
        return midpoints.get(key)!;
      };
    faces = faces.flatMap(([i, j, k]) => {
      const a = mid(i, j),
        b = mid(j, k),
        d = mid(k, i);
      return [
        [i, a, d],
        [j, b, a],
        [k, d, b],
        [a, b, d],
      ];
    });
  }
  const corners = points.map((): Vec[] => []);
  for (const f of faces) {
    const m = unit(f.map((i) => points[i]).reduce(add));
    for (const i of f) corners[i].push(m);
  }
  return points.map((p, i) => {
    const u = unit(cross(p, [0.1, 1, 0.1])),
      w = cross(p, u),
      angle = (q: Vec) => atan2(dp(q, w), dp(q, u));
    return [p, corners[i].sort((a, b) => angle(a) - angle(b)), u, w] as const;
  });
}

export function buildPlanet() {
  const globeCells = cells();
  const rnd = random(514);

  let vertices: number[] = [];
  const lights: number[] = [];
  const palette = [
    "113d64",
    "17618a",
    "248b9a",
    "55b8ac",
    "efd086",
    "aac468",
    "70a86a",
    "428464",
    "546967",
    "fff1ce",
  ].map(rgb);
  function tri(a: Vec, b: Vec, d: Vec, col: Vec, k = 0) {
    const n = unit(cross(sub(b, a), sub(d, a)));
    for (const p of [a, b, d]) vertices.push(...p, ...n, ...col, k);
  }
  function solid(p: Vec, ring: Vec[], col: Vec, h: number, edge: number, k = 0) {
    const outer = ring.map((q) => mul(q, h)),
      inner = outer.map((q) => mix(q, mul(p, h + 0.002), edge));
    for (let i = 0; i < ring.length; i++) {
      const j = (i + 1) % ring.length;
      const a = inner[i],
        b = inner[j];
      tri(mul(p, h), a, b, col, k);
      if (edge) {
        const color = mul(col, 0.8);
        tri(a, outer[i], outer[j], color);
        tri(a, outer[j], b, color);
      }
      if (h > 1) {
        const e = mul(ring[i], 0.996),
          f = mul(ring[j], 0.996),
          shade = mul(col, 0.58);
        tri(outer[i], e, f, shade);
        tri(outer[i], f, outer[j], shade);
      }
    }
  }
  for (const [p, ring, u, w] of globeCells) {
    const [x, y, z] = p; // Sample the terrain in 3D to avoid seams at the poles.
    const h =
      sin(5 * x + 2 * sin(3 * y) + 2 * z) +
      0.83 * cos(5.5 * y - 3 * z + sin(5 * x)) +
      0.5 * sin(9 * z + 6 * x - 5 * y) +
      0.35 * cos(14 * y + 8 * x + 7 * z) +
      0.2 * sin(21 * x - 11 * z) +
      0.26 * rnd() -
      0.25;
    const ice = abs(y) > 0.88 + 0.045 * sin(x * 14 + z * 4);
    const zone = ice
      ? 9
      : h < -1.35
        ? 0
        : h < -0.72
          ? 1
          : h < -0.34
            ? 2
            : h < 0
              ? 3
              : h < 0.24
                ? 4
                : h < 0.63
                  ? 5
                  : h < 1
                    ? 6
                    : h < 1.53
                      ? 7
                      : 8;
    const height = ice ? 1.013 : h < 0 ? 1 : 1.009 + min(h, 2) * 0.012;
    const color = mul(palette[zone], 0.932 + 0.128 * rnd());
    solid(p, ring, color, height, zone < 4 ? 0.026 : 0.048, zone < 4 ? 1 : 0);
    const pt = (a: number, b: number, r: number) => add(mul(p, r), add(mul(u, a), mul(w, b)));
    function hill(cx: number, cy: number, r: number, H: number, rock: Vec, cap: boolean) {
      const q = pt(cx, cy, height + H),
        base = Array.from({ length: 6 }, (_, i) =>
          pt(cx + r * cos((i * T) / 6), cy + r * sin((i * T) / 6), height - 0.001),
        );
      for (let i = 0; i < 6; i++) {
        const a = base[i],
          b = base[(i + 1) % 6];
        tri(a, b, q, rock);
        if (cap) {
          const f = add(mix(q, a, 0.47 + (i % 2) * 0.16), mul(p, 0.001)),
            e = add(mix(q, b, 0.47 + ((i + 1) % 2) * 0.16), mul(p, 0.001));
          tri(f, e, add(q, mul(p, 0.001)), palette[9]);
        }
      }
    }
    if (zone === 8) {
      const rugged = rnd();
      hill(
        0.004 * sin(z * 56),
        0.007 * sin(x * 40),
        0.033,
        0.013 + rugged * 0.042,
        mul(palette[8], 1.16),
        rugged > 0.38,
      );
    } else if ((zone === 7 || zone === 6) && rnd() < 0.51) {
      for (let i = 0; i < 3; i++) {
        const a = (T * i) / 3;
        hill(0.013 * cos(a), 0.013 * sin(a), 0.012, 0.025 + rnd() * 0.016, rgb("245951"), false);
      }
    } else if (zone >= 4 && zone < 7 && rnd() < 0.16) {
      for (let i = 0; i < 5; i++) {
        const q = pt((rnd() - 0.5) * 0.045, (rnd() - 0.5) * 0.045, height + 0.003);
        lights.push(...q, 0, 0, 0, 1, 0.72, 0.32, 3 + rnd() * 3);
      }
    }
  }
  // Long tapered banks of high cloud on an independently rotating sphere.
  const terrain = new Float32Array(vertices);
  vertices = [];
  for (let i = 0; i < 23; i++) {
    const a = rnd() * T,
      b = (rnd() - 0.5) * 2.12;
    for (let j = 0; j < 7; j++) {
      const lon = a + rnd() * 0.22,
        lat = b + 0.007 * j + rnd() * 0.023,
        l = 0.045 + rnd() * 0.17,
        r = 0.006 + rnd() * 0.022;
      const f = (t: number, d: number) =>
        [sin(lon + t * l) * cos(lat + d), sin(lat + d), cos(lon + t * l) * cos(lat + d)].map(
          (x) => x * (1.044 + j * 0.0006),
        );
      for (let k = 0; k < 12; k++) {
        const s = k / 6 - 1,
          e = (k + 1) / 6 - 1,
          a = r * sqrt(max(0, 1 - s * s)),
          b = r * sqrt(max(0, 1 - e * e)),
          col = rgb("fff4d8");
        if (k > 0) tri(f(s, -a), f(e, -b), f(s, a), col, 2);
        if (k < 11) tri(f(s, a), f(e, -b), f(e, b), col, 2);
      }
    }
  }
  return { terrain, lights: new Float32Array(lights), clouds: new Float32Array(vertices) };
}
