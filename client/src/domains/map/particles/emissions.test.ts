import { readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import { DEPOSIT_RESOURCES, type DepositLevel, type MapDeposit, depositFrame } from "../deposits";
import { type MapEntity, SPRITE_FRAME, buildingDrawing } from "../entities";
import { createHexLayout, hexCenter } from "../hexLayout";
import { createParticleSample, layersOf, sampleParticle } from "./effects";
import { DEPOSIT_EMISSIONS, EMISSIONS, depositEmittersOf, emittersOf } from "./emissions";

const layout = createHexLayout(32);
const map = { columns: 10 };

const building = (tile: number, sprite: string, emits = true): MapEntity => ({
  id: tile,
  tile,
  ...buildingDrawing(sprite, 1)!,
  tint: 0xffffff,
  emits,
});

/** The buildings drawn without any chimney: nothing but caps, vents and flagpoles on their roofs. */
const WITHOUT_CHIMNEY = [
  ...["farm", "habitat", "logistics_node", "oil_silo", "solar_plant", "uranium_mine", "vehicle_factory", "water_pump"]
    // at every level
    .flatMap((type) => [1, 2, 3].map((level) => `${type}_${level}`)),
  ...["fort_1", "mine_1", "observation_post_1", "recycling_plant_1", "small_arms_factory_1", "workshop_1"],
];

describe("what buildings give off", () => {
  it("is known of all the art there is, for a new one's chimneys not to be forgotten", () => {
    const [folder] = readdirSync("raw-assets/entities").filter((name) => name.startsWith("buildings"));
    const art = readdirSync(join("raw-assets/entities", folder))
      .map((name) => name.replace(/\.png$/, ""))
      .filter((key) => !key.endsWith("_mark") && key !== "district_empty");
    expect([...Object.keys(EMISSIONS), ...WITHOUT_CHIMNEY].sort()).toStrictEqual(art.sort());
  });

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
    // three times the size its chimney is given, for it to show
    expect(emitter.scale).toBeCloseTo((3 * scale * 2 * layout.size) / SPRITE_FRAME.height);
  });

  it.each([
    ["bandit_camp", "campEmbers"],
    ["alien_nest", "nestSpores"],
  ])("lights visible %s levels", (key, effect) => {
    for (const level of [1, 2, 3]) {
      const sprite = key + "_" + level;
      const lights = emittersOf(map, layout, [building(1, sprite), building(2, sprite, false)]);
      expect(lights.map((light) => light.effect)).toEqual(level === 3 ? [effect, effect] : [effect]);
    }
  });

  it.each([1, 2, 3])("lights the lens and glass of an active tier %i lab", (level) => {
    const sprite = `research_lab_${level}`;
    const lights = emittersOf(map, layout, [building(1, sprite), building(2, sprite, false)]);
    expect(lights.map((light) => light.effect)).toEqual(["lensGlint", ...Array(level - 1).fill("gleam")]);
    expect(new Set(lights.map((light) => light.seed)).size).toBe(level);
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

describe("what deposits do", () => {
  const LEVELS: readonly DepositLevel[] = [1, 2, 3];
  const deposit = (tile: number, resource: MapDeposit["resource"], extra: Partial<MapDeposit> = {}): MapDeposit => ({
    tile,
    resource,
    level: 2,
    depleting: false,
    exhausted: false,
    covered: false,
    ...extra,
  });
  const every = DEPOSIT_RESOURCES.flatMap((resource) => LEVELS.map((level) => deposit(23, resource, { level })));

  it("is told for each of them, by the art there is", () => {
    const [folder] = readdirSync("raw-assets").filter((name) => name.startsWith("deposits"));
    const art = readdirSync(join("raw-assets", folder)).filter((name) => !name.startsWith("chip_"));
    expect(every.map(depositFrame).sort()).toStrictEqual([...art].sort());
    expect(
      Object.keys(DEPOSIT_EMISSIONS)
        .map((key) => `${key}.png`)
        .sort(),
    ).toStrictEqual([...art].sort());
  });

  it("is more of the same the richer they are", () => {
    for (const resource of DEPOSIT_RESOURCES) {
      const counts = LEVELS.map((level) => DEPOSIT_EMISSIONS[`${resource}_${level}`].length);
      expect(counts[0]).toBeGreaterThan(0);
      expect(counts[1]).toBeGreaterThan(counts[0]);
      expect(counts[2]).toBeGreaterThan(counts[1]);
    }
  });

  it("stays about their tile: no further than a quarter of a hex over its neighbours", () => {
    const center = hexCenter(layout, { col: 3, row: 2 });
    const sample = createParticleSample();
    const furthest = { x: 0, y: 0 };
    for (const emitter of depositEmittersOf(map, layout, every)) {
      for (const layer of layersOf(emitter.effect)) {
        for (let step = 0; step < 400; step++) {
          sampleParticle(layer, emitter, step % layer.count, step / 7, sample);
          furthest.x = Math.max(furthest.x, Math.abs(sample.x - center.x));
          furthest.y = Math.max(furthest.y, Math.abs(sample.y - center.y));
        }
      }
    }
    expect(furthest.x).toBeLessThan(0.75 * layout.width);
    expect(furthest.y).toBeLessThan(1.5 * layout.size);
  });

  it("is each its own, on the tile and from one tile to the next", () => {
    const emitters = depositEmittersOf(map, layout, [deposit(4, "metals", { level: 3 }), deposit(5, "metals")]);
    expect(new Set(emitters.map(({ seed }) => seed)).size).toBe(emitters.length);
  });

  it("is nothing under a building, nor for one that ran dry", () => {
    const gone = [deposit(1, "oil", { covered: true }), deposit(2, "uranium", { exhausted: true })];
    expect(depositEmittersOf(map, layout, gone)).toStrictEqual([]);
  });
});
