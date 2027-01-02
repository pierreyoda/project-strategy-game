import { depositArt, depositLayout } from "../depositArt";
import type { DepositLevel, DepositResource, MapDeposit } from "../deposits";
import { type EntitySprite, type MapEntity, SPRITE_FRAME, entityCoords } from "../entities";
import { type HexLayout, hexCenter } from "../hexLayout";
import type { HexMapData } from "../hexMap";
import type { ParticleEffect, ParticleEmitter } from "./effects";

/** Something the art of a tile gives off: what, from where in the sprites' frame, and how large. */
export type Emission = { effect: ParticleEffect; x: number; y: number; scale: number };

/**
 * What the buildings' art gives off, by the sprite key their scripts name it by: the mouths of the
 * chimneys drawn in `art/buildings`, whose sprites are drawn without any smoke of their own. The
 * generator in `art/buildings/kit` prints the entries of the buildings it draws.
 *
 * By art rather than by building: a chimney is where the drawing has one, whatever a script calls the
 * building or makes of its levels. A key missing here gives off nothing.
 */
export const EMISSIONS: Readonly<Partial<Record<string, readonly Emission[]>>> = {
  bandit_camp_1: [{ effect: "campEmbers", x: 456, y: 862, scale: 0.23 }],
  bandit_camp_2: [{ effect: "campEmbers", x: 490, y: 920, scale: 0.25 }],
  bandit_camp_3: [
    { effect: "campEmbers", x: 350, y: 945, scale: 0.22 },
    { effect: "campEmbers", x: 718, y: 945, scale: 0.22 },
  ],
  alien_nest_1: [{ effect: "nestSpores", x: 550, y: 960, scale: 0.32 }],
  alien_nest_2: [{ effect: "nestSpores", x: 555, y: 960, scale: 0.36 }],
  alien_nest_3: [
    { effect: "nestSpores", x: 294, y: 989, scale: 0.3 },
    { effect: "nestSpores", x: 575, y: 989, scale: 0.36 },
  ],
  mine_2: [{ effect: "smoke", x: 368, y: 448, scale: 0.42 }],
  mine_3: [
    { effect: "smoke", x: 267, y: 405, scale: 0.5 },
    { effect: "smoke", x: 365, y: 369, scale: 0.46 },
  ],
  oil_well_1: [{ effect: "flame", x: 853, y: 514, scale: 0.86 }],
  oil_well_2: [{ effect: "flame", x: 906, y: 485, scale: 1.06 }],
  oil_well_3: [{ effect: "flame", x: 992, y: 573, scale: 1.25 }],
  oil_plant_1: [{ effect: "smoke", x: 771, y: 286, scale: 0.44 }],
  oil_plant_2: [{ effect: "smoke", x: 832, y: 296, scale: 0.58 }],
  oil_plant_3: [
    { effect: "smoke", x: 774, y: 285, scale: 0.62 },
    { effect: "smoke", x: 910, y: 318, scale: 0.62 },
  ],
  fission_reactor_1: [{ effect: "steam", x: 453, y: 318, scale: 0.42 }],
  fission_reactor_2: [{ effect: "steam", x: 367, y: 288, scale: 0.72 }],
  fission_reactor_3: [
    { effect: "steam", x: 293, y: 285, scale: 0.85 },
    { effect: "steam", x: 821, y: 285, scale: 0.85 },
  ],
  // The objective lens, then the vaulted skylight or the two glass pods.
  research_lab_1: [{ effect: "lensGlint", x: 285, y: 459, scale: 0.31 }],
  research_lab_2: [
    { effect: "lensGlint", x: 220, y: 430, scale: 0.29 },
    { effect: "gleam", x: 817, y: 806, scale: 0.21 },
  ],
  research_lab_3: [
    { effect: "lensGlint", x: 318, y: 342, scale: 0.33 },
    { effect: "gleam", x: 244, y: 818, scale: 0.21 },
    { effect: "gleam", x: 862, y: 818, scale: 0.21 },
  ],
  workshop_2: [{ effect: "smoke", x: 825, y: 407, scale: 0.5 }],
  workshop_3: [{ effect: "smoke", x: 899, y: 338, scale: 0.58 }],
  recycling_plant_2: [{ effect: "smoke", x: 804, y: 323, scale: 0.52 }],
  recycling_plant_3: [
    { effect: "smoke", x: 683, y: 288, scale: 0.55 },
    { effect: "smoke", x: 838, y: 303, scale: 0.55 },
  ],
  small_arms_factory_2: [{ effect: "smoke", x: 536, y: 256, scale: 0.5 }],
  small_arms_factory_3: [{ effect: "smoke", x: 526, y: 222, scale: 0.55 }],
  extraction_node_1: [
    { effect: "steam", x: 404, y: 365, scale: 0.44 },
    { effect: "steam", x: 742, y: 326, scale: 0.4 },
  ],
};

/** How many times larger than its chimney's `scale` a plume is drawn, for it to show from where a map is played. */
const PLUME_SIZE = 3;

/** Anchor effects to each cluster in the same frame the sprite builder uses. */
function depositEffects(resource: DepositResource, level: DepositLevel): Emission[] {
  const drops = depositArt[resource] === "B";
  return depositLayout[level].flatMap(([x, y, width], index): Emission[] => {
    const at = (effect: ParticleEffect, dx: number, dy: number, size: number): Emission => ({
      effect,
      x: Math.round(x + dx * width),
      y: Math.round(y + dy * width),
      scale: (size * width) / 400,
    });
    switch (resource) {
      case "water":
        return [
          at("ripples", 0, drops ? 0.31 : 0.12, 0.72),
          at("glint", drops ? -0.14 : -0.05, drops ? -0.17 : 0.04, 0.54),
        ];
      case "oil":
        return [at("seep", 0, drops ? 0.32 : 0.08, 0.88)];
      case "metals":
        return [at("sparkles", 0, 0, 0.92), at("gleam", index === 0 ? -0.08 : 0.03, -0.19, 0.92)];
      case "uranium":
        return [at("radiance", 0, -0.09, 0.86)];
    }
  });
}

export const DEPOSIT_EMISSIONS: Readonly<Record<`${DepositResource}_${DepositLevel}`, readonly Emission[]>> = {
  water_1: depositEffects("water", 1),
  water_2: depositEffects("water", 2),
  water_3: depositEffects("water", 3),
  oil_1: depositEffects("oil", 1),
  oil_2: depositEffects("oil", 2),
  oil_3: depositEffects("oil", 3),
  metals_1: depositEffects("metals", 1),
  metals_2: depositEffects("metals", 2),
  metals_3: depositEffects("metals", 3),
  uranium_1: depositEffects("uranium", 1),
  uranium_2: depositEffects("uranium", 2),
  uranium_3: depositEffects("uranium", 3),
};

const emissionsOf = ({ entitySet, base }: EntitySprite): readonly Emission[] =>
  (entitySet === "buildings" && EMISSIONS[base.replace(/\.png$/, "")]) || [];

/** More than any tile's art gives off, for the emitters of two tiles never to share a seed. */
const SEEDS_PER_TILE = 16;

type EmittingMap = Pick<HexMapData, "columns">;

/** The emitters of a tile's art, in the coordinates the map's layers are drawn in. */
const placed = (
  { columns }: EmittingMap,
  layout: HexLayout,
  tile: number,
  emissions: readonly Emission[],
  size = 1,
): ParticleEmitter[] => {
  // a tile's art is its frame fitted to the hex, so what is placed in the one is placed the same way in the other
  const unit = { x: layout.width / SPRITE_FRAME.width, y: (2 * layout.size) / SPRITE_FRAME.height };
  const center = hexCenter(layout, entityCoords(columns, tile));
  return emissions.map(({ effect, x, y, scale }, index) => ({
    effect,
    x: center.x + (x - SPRITE_FRAME.width / 2) * unit.x,
    y: center.y + (y - SPRITE_FRAME.height / 2) * unit.y,
    scale: size * scale * unit.y,
    // the tile's, so that a plume stays the same one from one turn to the next
    seed: SEEDS_PER_TILE * tile + index,
  }));
};

/** The emitters of the entities at work on a map. */
export const emittersOf = (map: EmittingMap, layout: HexLayout, entities: readonly MapEntity[]): ParticleEmitter[] =>
  entities
    .filter(({ emits }) => emits)
    .flatMap(({ tile, sprite }) => placed(map, layout, tile, emissionsOf(sprite), PLUME_SIZE));

/** The emitters of the deposits in sight of a map: neither those under a building nor those that ran dry. */
export const depositEmittersOf = (
  map: EmittingMap,
  layout: HexLayout,
  deposits: readonly MapDeposit[],
): ParticleEmitter[] =>
  deposits
    .filter(({ covered, exhausted }) => !covered && !exhausted)
    .flatMap(({ tile, resource, level }) => placed(map, layout, tile, DEPOSIT_EMISSIONS[`${resource}_${level}`]));
