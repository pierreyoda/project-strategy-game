import { readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import { type MapEntity, SPRITE_FRAME, buildingDrawing } from "../entities";
import { createHexLayout, hexCenter } from "../hexLayout";
import { EMISSIONS, emittersOf } from "./emissions";

const layout = createHexLayout(32);
const map = { columns: 10 };

const building = (tile: number, sprite: string, emits = true): MapEntity => ({
  id: tile,
  tile,
  ...buildingDrawing(sprite, 1)!,
  tint: 0xffffff,
  emits,
});

describe("what buildings give off", () => {
  it("comes from art there is, from within its frame", () => {
    const [folder] = readdirSync("raw-assets/entities").filter((name) => name.startsWith("buildings"));
    const art = readdirSync(join("raw-assets/entities", folder));
    for (const [key, emissions] of Object.entries(EMISSIONS)) {
      expect(art).toContain(`${key}.png`);
      for (const { x, y, scale } of emissions!) {
        expect(x).toBeGreaterThan(0);
        expect(x).toBeLessThan(SPRITE_FRAME.width);
        expect(y).toBeGreaterThan(0);
        expect(y).toBeLessThan(SPRITE_FRAME.height);
        expect(scale).toBeGreaterThan(0);
      }
    }
  });

  it("rises from the chimney's place on the building's tile", () => {
    const [{ x, y, scale }] = EMISSIONS.mine_2!;
    const center = hexCenter(layout, { col: 3, row: 2 });
    const [emitter, ...others] = emittersOf(map, layout, [building(23, "mine_2")]);
    expect(others).toHaveLength(0);
    expect(emitter.x).toBeCloseTo(center.x + (x / SPRITE_FRAME.width - 0.5) * layout.width);
    expect(emitter.y).toBeCloseTo(center.y + (y / SPRITE_FRAME.height - 0.5) * 2 * layout.size);
    expect(emitter.scale).toBeCloseTo((scale * 2 * layout.size) / SPRITE_FRAME.height);
  });

  it("is one plume a chimney, each its own", () => {
    const emitters = emittersOf(map, layout, [building(1, "mine_3"), building(2, "mine_3")]);
    expect(emitters).toHaveLength(4);
    expect(new Set(emitters.map(({ seed }) => seed)).size).toBe(4);
  });

  it("is nothing for a building not at work, or whose art has no chimney", () => {
    expect(emittersOf(map, layout, [building(1, "mine_3", false), building(2, "solar_plant_3")])).toStrictEqual([]);
  });
});
