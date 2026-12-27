import type { Gender, LeaderMeta } from "../../session/protocol";

export const WIDTH = 180;
export const HEIGHT = 207;
const COLUMNS = 8;

/** Whose the busts of a cast of 24 are, in the order of the sheet: `man` in `art/mayors/models/cast.py`. */
const CAST = "wmwmwmwmmwmwmwmwmwmwwmwm";
const slotsOf = (letter: string) => [...(CAST + CAST)].flatMap((of, slot) => (of === letter ? [slot] : []));
/** The slots of each gender's sculpts, over the two casts the sheet has. */
export const SCULPTS: Record<Gender, readonly number[]> = { woman: slotsOf("w"), man: slotsOf("m") };

/** What sets a leader's looks: their number, which nobody else ever has, and their gender. */
type Sitter = Pick<LeaderMeta, "number" | "gender">;

const MASK = (1 << 27) - 1;

// A permutation on 27 bits. Multiplication by odd numbers and xor shifts
// are reversible, so different blocks of leaders never lose their identity.
function scramble(value: number) {
  let n = value & MASK;
  n = Math.imul(n ^ (n >>> 13), 0x45d9f3b) & MASK;
  n = Math.imul(n ^ (n >>> 11), 0x119de1f3) & MASK;
  return n ^ (n >>> 14);
}

// Five bits for lightness and four each for warmth and undertone.
// Distinct red levels keep all 8,192 entries in each palette distinct.
function complexion(key: number) {
  const r = 116 + 4 * (key >>> 8);
  const g = Math.round(r * 0.81 - 34) + ((key >>> 4) & 15);
  const b = Math.round(g * 0.79 - 16) + (key & 15);
  return [r, g, b];
}

function hairColor(key: number) {
  const level = key >>> 8;
  const r = level < 16 ? 27 + level * 4 : 98 + (level - 16) * 10;
  const g = Math.round(r * (level >= 26 ? 0.89 : 0.58)) + ((key >>> 4) & 15);
  const b = Math.round(level >= 26 ? r * 0.82 : 26 + r * 0.22) + (key & 15);
  return [r, g, b];
}

/** Cycle through every sculpt of a gender's before reusing one. For each sculpt the remaining
 * 27 bits tell billions of leaders apart, far more than a game ever names. */
export function appearance(seed: number, { number, gender }: Sitter) {
  const sculpts = SCULPTS[gender];
  const slot = number % sculpts.length;
  const world = scramble(seed ^ (seed >>> 23));
  const face = sculpts[(slot * 17 + world) % sculpts.length];
  const variant = scramble(Math.floor(number / sculpts.length) ^ world ^ Math.imul(slot + 1, 0x5bd1e995));
  return {
    face,
    mirror: Boolean(variant & 1),
    skin: complexion((variant >>> 1) & 8191),
    hair: hairColor(variant >>> 14),
  };
}

// The lower half of the sheet encodes visible material coverage in RGB.
// Preserve baked light and rim highlights on dark materials.
export function colorize(
  pixels: Uint8ClampedArray,
  masks: Uint8ClampedArray,
  look: ReturnType<typeof appearance>,
  tint: number,
) {
  const stripe = [(tint >>> 16) & 255, (tint >>> 8) & 255, tint & 255];
  for (let p = 0; p < pixels.length; p += 4) {
    const skin = masks[p],
      hair = masks[p + 1],
      uniform = masks[p + 2];
    const total = skin + hair + uniform;
    if (!total) continue;
    const light = (pixels[p] + pixels[p + 1] + pixels[p + 2]) / 3;
    const highlight = Math.max(0, (light - 231) / 24);
    for (let c = 0; c < 3; c++) {
      const target = (skin * look.skin[c] + hair * look.hair[c] + uniform * stripe[c]) / total;
      const lit = target * Math.min(1, light / 211) + highlight * (255 - target) * 0.42;
      pixels[p + c] += ((lit - pixels[p + c]) * Math.min(total, 255)) / 255;
    }
  }
}

export function paint(canvas: HTMLCanvasElement, sheet: HTMLImageElement, seed: number, leader: Sitter, tint: number) {
  const look = appearance(seed, leader);
  const x = (look.face % COLUMNS) * WIDTH;
  const y = Math.floor(look.face / COLUMNS) * HEIGHT;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context) return;
  const frame = (top: number) => {
    context.clearRect(0, 0, WIDTH, HEIGHT);
    context.drawImage(sheet, x, top, WIDTH, HEIGHT, 0, 0, WIDTH, HEIGHT);
    return context.getImageData(0, 0, WIDTH, HEIGHT);
  };
  const mask = frame(y + sheet.naturalHeight / 2);
  const base = frame(y);
  colorize(base.data, mask.data, look, tint);
  context.putImageData(base, 0, 0);
  canvas.style.transform = look.mirror ? "scaleX(-1)" : "";
}
