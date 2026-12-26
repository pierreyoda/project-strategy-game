import { describe, expect, it } from "vitest";
import { appearance, colorize, HEIGHT, WIDTH } from "./portrait";
import sharp from "sharp";
import { join } from "node:path";

describe("mayor portraits", () => {
  it("uses the same appearance across visits and a different cast in another game", () => {
    const first = appearance(39, 7);
    appearance(39, 20);
    expect(appearance(39, 7)).toStrictEqual(first);
    expect(appearance(40, 7)).not.toStrictEqual(first);
  });
  it("uses every sculpt before repeating and distinguishes settlements that share one", () => {
    for (const seed of [0, 83, 0xffffffff]) {
      const faces = Array.from({ length: 48 }, (_, i) => appearance(seed, i).face);
      expect(new Set(faces).size).toBe(48);
      const identities = new Set<string>();
      for (let id = 0; id < 10000; id++) identities.add(JSON.stringify(appearance(seed, id)));
      expect(identities.size).toBe(10000);
      expect(appearance(seed, 0xffffffff)).not.toStrictEqual(appearance(seed, 0xffffffff - 48));
    }
  });
  it("changes only the uniform when the owning nation changes", () => {
    const look = appearance(42, 9);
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
