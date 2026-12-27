import { describe, expect, it } from "vitest";
import { appearance, colorize, HEIGHT, SCULPTS, WIDTH } from "./portrait";
import sharp from "sharp";
import { join } from "node:path";

const GENDERS = ["woman", "man"] as const;

describe("leader portraits", () => {
  it("uses the same appearance across visits and a different cast in another game", () => {
    const leader = { number: 7, gender: "woman" } as const;
    const first = appearance(39, leader);
    appearance(39, { number: 20, gender: "man" });
    expect(appearance(39, leader)).toStrictEqual(first);
    expect(appearance(40, leader)).not.toStrictEqual(first);
  });
  it("gives a woman a woman's face and a man a man's", () => {
    expect([...SCULPTS.woman, ...SCULPTS.man].toSorted((a, b) => a - b)).toEqual(
      Array.from({ length: 48 }, (_, i) => i),
    );
    for (const gender of GENDERS) {
      const faces = Array.from({ length: 200 }, (_, number) => appearance(42, { number, gender }).face);
      expect(new Set(faces)).toEqual(new Set(SCULPTS[gender]));
    }
  });
  it("uses every sculpt of a gender before repeating and distinguishes leaders who share one", () => {
    for (const seed of [0, 83, 0xffffffff]) {
      const identities = new Set<string>();
      for (const gender of GENDERS) {
        const faces = Array.from({ length: 24 }, (_, number) => appearance(seed, { number, gender }).face);
        expect(new Set(faces).size).toBe(24);
        for (let number = 0; number < 10000; number++)
          identities.add(JSON.stringify(appearance(seed, { number, gender })));
      }
      expect(identities.size).toBe(20000);
    }
  });
  it("changes only the uniform when the owning nation changes", () => {
    const look = appearance(42, { number: 9, gender: "man" });
    const paint = (tint: number) => {
      const pixels = new Uint8ClampedArray(16).fill(211);
      colorize(
        pixels,
        new Uint8ClampedArray([255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 0, 255]),
        look,
        tint,
      );
      return [...pixels];
    };
    expect(paint(0x3344ff)).toEqual([...look.skin, 211, ...look.hair, 211, 51, 68, 255, 211, 211, 211, 211, 211]);
    expect(paint(0xffcc00)).toEqual([...look.skin, 211, ...look.hair, 211, 255, 204, 0, 211, 211, 211, 211, 211]);
  });
  it("ships 48 portraits with separate skin, hair and stripe masks", async () => {
    const sheet = sharp(join(import.meta.dirname, "portraits.webp"));
    const { info, data } = await sheet.ensureAlpha().raw().toBuffer({ resolveWithObject: true });
    expect([info.width, info.height]).toEqual([8 * WIDTH, 12 * HEIGHT]);
    for (let i = 0; i < 48; i++) {
      const channels = new Set<number>();
      const offset = (6 + Math.floor(i / 8)) * HEIGHT * info.width + (i % 8) * WIDTH;
      for (let y = 0; y < HEIGHT; y++)
        for (let x = 0; x < WIDTH; x++) {
          const p = 4 * (offset + y * info.width + x);
          for (let c = 0; c < 3; c++) if (data[p + c] > 240) channels.add(c);
        }
      expect(channels.size, "portrait " + i).toBe(3);
    }
  });
});
