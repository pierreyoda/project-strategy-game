import type { MapDeposit } from "../deposits";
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
  workshop_2: [{ effect: "smoke", x: 825, y: 407, scale: 0.5 }],
  workshop_3: [{ effect: "smoke", x: 899, y: 338, scale: 0.58 }],
  recycling_plant_2: [{ effect: "smoke", x: 804, y: 323, scale: 0.52 }],
  recycling_plant_3: [
    { effect: "smoke", x: 683, y: 288, scale: 0.55 },
    { effect: "smoke", x: 838, y: 303, scale: 0.55 },
  ],
};

/**
 * What the deposits' art gives off, by its frame: water ripples and catches the light, oil seeps, metal
 * gleams facet by facet and uranium glows. At the places `art/deposits/deposits.mjs` draws them - the foot
 * and the highlight of each drop, the middle of each slick and rock, each facet turned to the light.
 */
export const DEPOSIT_EMISSIONS: Readonly<
  Record<`${MapDeposit["resource"]}_${MapDeposit["level"]}`, readonly Emission[]>
> = {
  water_1: [
    { effect: "ripples", x: 555, y: 728, scale: 1 },
    { effect: "glint", x: 510, y: 591, scale: 0.8 },
  ],
  water_2: [
    { effect: "ripples", x: 441, y: 709, scale: 1 },
    { effect: "ripples", x: 688, y: 766, scale: 0.72 },
    { effect: "glint", x: 396, y: 572, scale: 0.8 },
    { effect: "glint", x: 656, y: 668, scale: 0.6 },
  ],
  water_3: [
    { effect: "ripples", x: 422, y: 690, scale: 1.05 },
    { effect: "ripples", x: 707, y: 738, scale: 0.8 },
    { effect: "ripples", x: 555, y: 871, scale: 0.62 },
    { effect: "glint", x: 375, y: 546, scale: 0.85 },
    { effect: "glint", x: 671, y: 629, scale: 0.65 },
    { effect: "glint", x: 527, y: 786, scale: 0.5 },
  ],
  oil_1: [{ effect: "seep", x: 555, y: 690, scale: 0.95 }],
  oil_2: [
    { effect: "seep", x: 422, y: 667, scale: 1 },
    { effect: "seep", x: 736, y: 770, scale: 0.72 },
  ],
  oil_3: [
    { effect: "seep", x: 394, y: 648, scale: 1.08 },
    { effect: "seep", x: 760, y: 743, scale: 0.82 },
    { effect: "seep", x: 565, y: 895, scale: 0.62 },
  ],
  metals_1: [
    { effect: "sparkles", x: 555, y: 690, scale: 0.95 },
    { effect: "gleam", x: 535, y: 590, scale: 0.8 },
    { effect: "gleam", x: 514, y: 668, scale: 1.05 },
  ],
  metals_2: [
    { effect: "sparkles", x: 422, y: 667, scale: 1 },
    { effect: "sparkles", x: 736, y: 770, scale: 0.72 },
    { effect: "gleam", x: 401, y: 562, scale: 0.8 },
    { effect: "gleam", x: 379, y: 644, scale: 1.1 },
    { effect: "gleam", x: 683, y: 696, scale: 0.65 },
    { effect: "gleam", x: 704, y: 753, scale: 0.8 },
  ],
  metals_3: [
    { effect: "sparkles", x: 394, y: 648, scale: 1.08 },
    { effect: "sparkles", x: 760, y: 743, scale: 0.82 },
    { effect: "sparkles", x: 565, y: 895, scale: 0.62 },
    { effect: "gleam", x: 371, y: 534, scale: 0.85 },
    { effect: "gleam", x: 347, y: 623, scale: 1.15 },
    { effect: "gleam", x: 756, y: 663, scale: 0.7 },
    { effect: "gleam", x: 265, y: 699, scale: 0.85 },
    { effect: "gleam", x: 725, y: 724, scale: 0.9 },
    { effect: "gleam", x: 746, y: 788, scale: 0.65 },
    { effect: "gleam", x: 538, y: 881, scale: 0.7 },
  ],
  uranium_1: [{ effect: "radiance", x: 555, y: 690, scale: 0.95 }],
  uranium_2: [
    { effect: "radiance", x: 422, y: 667, scale: 1 },
    { effect: "radiance", x: 736, y: 770, scale: 0.72 },
  ],
  uranium_3: [
    { effect: "radiance", x: 394, y: 648, scale: 1.08 },
    { effect: "radiance", x: 760, y: 743, scale: 0.82 },
    { effect: "radiance", x: 565, y: 895, scale: 0.62 },
  ],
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
): ParticleEmitter[] => {
  // a tile's art is its frame fitted to the hex, so what is placed in the one is placed the same way in the other
  const unit = { x: layout.width / SPRITE_FRAME.width, y: (2 * layout.size) / SPRITE_FRAME.height };
  const center = hexCenter(layout, entityCoords(columns, tile));
  return emissions.map(({ effect, x, y, scale }, index) => ({
    effect,
    x: center.x + (x - SPRITE_FRAME.width / 2) * unit.x,
    y: center.y + (y - SPRITE_FRAME.height / 2) * unit.y,
    scale: scale * unit.y,
    // the tile's, so that a plume stays the same one from one turn to the next
    seed: SEEDS_PER_TILE * tile + index,
  }));
};

/** The emitters of the entities at work on a map. */
export const emittersOf = (map: EmittingMap, layout: HexLayout, entities: readonly MapEntity[]): ParticleEmitter[] =>
  entities.filter(({ emits }) => emits).flatMap(({ tile, sprite }) => placed(map, layout, tile, emissionsOf(sprite)));

/** The emitters of the deposits in sight of a map: neither those under a building nor those that ran dry. */
export const depositEmittersOf = (
  map: EmittingMap,
  layout: HexLayout,
  deposits: readonly MapDeposit[],
): ParticleEmitter[] =>
  deposits
    .filter(({ covered, exhausted }) => !covered && !exhausted)
    .flatMap(({ tile, resource, level }) => placed(map, layout, tile, DEPOSIT_EMISSIONS[`${resource}_${level}`]));
