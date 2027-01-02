/**
 * Plates with a name on them, standing in for the raiders' art until there is some: see README.md for how to replace
 * one. Run from `client/`: `node art/raiders/placeholders.mjs`.
 */
import { fileURLToPath } from "node:url";
import sharp from "sharp";

/** Every picture to make, with what its plate says. Take a line off once its real art is in, or it is drawn over. */
const LAIRS = {
  bandit_camp_1: ["CAMP", "1"],
  bandit_camp_2: ["CAMP", "2"],
  bandit_camp_3: ["CAMP", "3"],
  alien_nest_1: ["NEST", "1"],
  alien_nest_2: ["NEST", "2"],
  alien_nest_3: ["NEST", "3"],
};
const UNITS = {
  bandit_band: ["BAND"],
  bandit_gun_trucks: ["GUN", "TRUCKS"],
  alien_swarm: ["SWARM"],
  alien_brute: ["BRUTE"],
};

/** The frame every sprite is drawn in, `SPRITE_FRAME` in `src/domains/map/entities.ts`, the hex filling it. */
const [WIDTH, HEIGHT] = [1110, 1280];
const DARK = "#0a1828";
const LIGHT = "#fffdf3";

const folder = (set) => fileURLToPath(new URL(`../../raw-assets/entities/${set}{m}{tps}/`, import.meta.url));

/** A gabled plate for what stands on the ground, a card for what moves: told apart zoomed out as well. */
const outline = (kind, { left, top, right, bottom }, inset) => {
  const [l, t, r, b] = [left + inset, top + inset, right - inset, bottom - inset];
  return kind === "lair"
    ? `M${l} ${t + 190}L${WIDTH / 2} ${t}L${r} ${t + 190}V${b}H${l}Z`
    : `M${l + 44} ${t}H${r}V${b - 44}L${r - 44} ${b}H${l}V${t + 44}Z`;
};

/** The lines of a plate, as large as they fit in it. */
const words = (lines, box, top, color) => {
  const longest = Math.max(...lines.map((line) => line.length));
  const height = box.bottom - top;
  const size = Math.min((box.right - box.left - 110) / (longest * 0.76), (height - 50) / (lines.length * 0.95));
  const first = top + height / 2 - ((lines.length - 1) * size * 0.95) / 2;
  return lines
    .map((line, index) => {
      const y = first + index * size * 0.95 + size * 0.36;
      return `<text x="${WIDTH / 2}" y="${y}" font-size="${size}" fill="${color}" text-anchor="middle">${line}</text>`;
    })
    .join("");
};

const frame = (body) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDTH}" height="${HEIGHT}" viewBox="0 0 ${WIDTH} ${HEIGHT}"><g font-family="Helvetica, Arial, sans-serif" font-weight="bold">${body}</g></svg>`;

/** The base, its words in white on a dark plate, and the mark: what takes the side's color, all but the words. */
const plate = (kind, lines, box) => {
  const top = kind === "lair" ? box.top + 130 : box.top;
  const base = `
    <path d="${outline(kind, box, 0)}" transform="translate(8 22)" fill="#040b14" opacity=".4"/>
    <path d="${outline(kind, box, 0)}" fill="${DARK}"/>
    <path d="${outline(kind, box, 14)}" fill="${LIGHT}"/>`;
  const mark = `
    <mask id="words" maskUnits="userSpaceOnUse" x="0" y="0" width="${WIDTH}" height="${HEIGHT}">
      <path d="${outline(kind, box, 30)}" fill="white"/>${words(lines, box, top, "black")}
    </mask>
    <path d="${outline(kind, box, 30)}" fill="white" mask="url(#words)"/>`;
  return { base: frame(base), mark: frame(mark) };
};

const write = async (set, name, { base, mark }) => {
  await sharp(Buffer.from(base))
    .png()
    .toFile(`${folder(set)}${name}.png`);
  await sharp(Buffer.from(mark))
    .png()
    .toFile(`${folder(set)}${name}_mark.png`);
};

const pictures = [
  ...Object.entries(LAIRS).map(([name, lines]) => {
    const box = { left: 215, top: 330, right: 895, bottom: 930 };
    return write("buildings", name, plate("lair", lines, box));
  }),
  // both styles, for `USE_NATO_COUNTERS`: above its strength row, which is lower for the painted one
  ...Object.entries(UNITS).flatMap(([name, lines]) => [
    write("units", name, plate("unit", lines, { left: 170, top: 380, right: 940, bottom: 800 })),
    write("units", `${name}_formation`, plate("unit", lines, { left: 170, top: 470, right: 940, bottom: 890 })),
  ]),
];
await Promise.all(pictures);
console.log(`${2 * pictures.length} PNGs in raw-assets/entities/`);
