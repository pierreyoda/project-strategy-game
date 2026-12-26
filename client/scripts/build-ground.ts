/** Seamless painted ground for the map shader. Run pnpm ground:build from client/. */
import { mkdir } from "node:fs/promises";
import sharp from "sharp";

const size = 512;
const output = "raw-assets/ground/terrains{m}";
await mkdir(output, { recursive: true });
const palette = {
  deep_water: ["#14467e", "#2984b5"],
  shallow_water: ["#208eb5", "#66d8cd"],
  flat: ["#77ae45", "#bfda60"],
  hills: ["#769741", "#aeba4d"],
  mountains: ["#737e79", "#abb18a"],
  ice: ["#a5d8ef", "#effbff"],
  rough_ice: ["#729fc8", "#c9eef6"],
};
for (const [name, [dark, light]] of Object.entries(palette)) {
  // Fixed seed per surface. Duplicate each brush stroke across wrapped edges.
  let seed = 12345;
  for (const c of name) seed = (31 * seed + c.charCodeAt(0)) | 0;
  const rand = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296;
  let svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}"><rect width="100%" height="100%" fill="${dark}"/><rect width="100%" height="100%" fill="${light}" opacity=".5"/>`;
  const water = name.endsWith("water"),
    ice = name.endsWith("ice");
  const stamp = (shape: string, extent: number) => {
    const x = rand() * size,
      y = rand() * size;
    for (const u of [x - size, x, x + size])
      for (const v of [y - size, y, y + size]) {
        if (u < -extent || v < -extent || u > size + extent || v > size + extent) continue;
        svg += `<g transform="translate(${u} ${v})">${shape}</g>`;
      }
  };
  // Overlapping broken swatches, finer and fainter toward the surface.
  for (const radius of [92, 46, 19, 7]) {
    for (let i = 0; i < Math.round((58 * 92) / radius); i++) {
      const w = radius * (0.48 + rand() * 0.63),
        h = w * (water ? 0.22 : 0.58);
      const points = Array.from({ length: 12 }, (_, j) => {
        const a = (j * Math.PI) / 6,
          k = 0.64 + rand() * 0.46;
        return [w * Math.cos(a) * k, h * Math.sin(a) * k].join(",");
      }).join(" ");
      stamp(
        `<polygon points="${points}" fill="${rand() < 0.5 ? dark : light}" opacity="${0.12 + rand() * 0.19}"/>`,
        2 * radius,
      );
    }
  }
  if (water) {
    for (let i = 0; i < 100; i++) {
      const w = 8 + rand() * 33;
      stamp(
        `<path d="M0 0 q${w / 4} -4 ${w / 2} -1 t${w / 2} 0 q${-w / 4} 5 ${-w / 2} 2 Z" fill="#d2ffff" opacity="${rand() * 0.26 + 0.08}"/>`,
        w + 4,
      );
    }
  } else if (ice) {
    for (let i = 0; i < 27; i++)
      stamp(
        `<g transform="rotate(${rand() * 360})"><path d="M0 0L32 8L47 4L88 26L45 8L33 10Z M32 9L46 29L39 26Z" fill="#509ac0" opacity=".27"/><path d="M0 0L32 8L47 4L88 26L47 1L32 6Z" fill="#fff" opacity=".74"/></g>`,
        100,
      );
  } else {
    for (let i = 0; i < 460; i++) {
      const r = 1 + rand() * 3;
      stamp(`<ellipse rx="${r}" ry="${r * 0.6}" fill="${rand() > 0.5 ? "#fff5b4" : "#3e5324"}" opacity=".22"/>`, 5);
    }
    if (name !== "mountains") {
      for (let i = 0; i < 48; i++) {
        const count = 3 + Math.floor(rand() * 4);
        const blades = Array.from({ length: count }, (_, j) => {
          const x = (j - (count - 1) / 2) * 2.5;
          const tip = x * 1.6 + rand() * 5 - 2;
          const h = 3 + rand() * 7;
          return `M${x} 0 Q${x} ${-h * 0.6} ${tip} ${-h} L${x + 2.6} 0Z`;
        }).join(" ");
        stamp(
          `<g opacity="${0.19 + rand() * 0.21}"><path d="${blades}" fill="#466d24"/><path transform="translate(-.6 -1.6)" d="${blades}" fill="#e1fa94"/></g>`,
          18,
        );
      }
    }
  }
  await sharp(Buffer.from(svg + "</svg>"))
    .removeAlpha()
    .png()
    .toFile(`${output}/${name}.png`);
}
