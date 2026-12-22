import { type EntitySprite, type MapEntity, SPRITE_FRAME, entityCoords } from "../entities";
import { type HexLayout, hexCenter } from "../hexLayout";
import type { HexMapData } from "../hexMap";
import type { ParticleEffect, ParticleEmitter } from "./effects";

/** Something a building's art gives off: what, from where in the sprites' frame, and how large. */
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
  mine_2: [{ effect: "smoke", x: 435, y: 345, scale: 0.42 }],
  mine_3: [
    { effect: "smoke", x: 385, y: 216, scale: 0.5 },
    { effect: "smoke", x: 435, y: 256, scale: 0.46 },
  ],
  oil_well_1: [{ effect: "flame", x: 733, y: 523, scale: 0.86 }],
  oil_well_2: [{ effect: "flame", x: 775, y: 432, scale: 1.06 }],
  oil_well_3: [{ effect: "flame", x: 829, y: 321, scale: 1.25 }],
  oil_plant_1: [{ effect: "smoke", x: 579, y: 427, scale: 0.44 }],
  oil_plant_2: [{ effect: "smoke", x: 589, y: 311, scale: 0.58 }],
  oil_plant_3: [
    { effect: "smoke", x: 607, y: 217, scale: 0.62 },
    { effect: "smoke", x: 697, y: 265, scale: 0.62 },
  ],
  fission_reactor_1: [{ effect: "steam", x: 681, y: 640, scale: 0.42 }],
  fission_reactor_2: [{ effect: "steam", x: 555, y: 401, scale: 0.72 }],
  fission_reactor_3: [{ effect: "steam", x: 555, y: 301, scale: 1.08 }],
  workshop_2: [{ effect: "smoke", x: 559, y: 363, scale: 0.5 }],
  workshop_3: [{ effect: "smoke", x: 559, y: 283, scale: 0.58 }],
  recycling_plant_2: [{ effect: "smoke", x: 569, y: 328, scale: 0.52 }],
  recycling_plant_3: [{ effect: "smoke", x: 569, y: 251, scale: 0.7 }],
};

const emissionsOf = ({ entitySet, base }: EntitySprite): readonly Emission[] =>
  (entitySet === "buildings" && EMISSIONS[base.replace(/\.png$/, "")]) || [];

/** More than any sprite gives off, for the emitters of two tiles never to share a seed. */
const SEEDS_PER_TILE = 8;

/** The emitters of the entities at work on a map, in the coordinates its layers are drawn in. */
export const emittersOf = (
  map: Pick<HexMapData, "columns">,
  layout: HexLayout,
  entities: readonly MapEntity[],
): ParticleEmitter[] => {
  // a sprite is its frame fitted to the hex, so what is placed in the one is placed the same way in the other
  const unit = { x: layout.width / SPRITE_FRAME.width, y: (2 * layout.size) / SPRITE_FRAME.height };
  return entities
    .filter(({ emits }) => emits)
    .flatMap(({ tile, sprite }) => {
      const center = hexCenter(layout, entityCoords(map.columns, tile));
      return emissionsOf(sprite).map(({ effect, x, y, scale }, index) => ({
        effect,
        x: center.x + (x - SPRITE_FRAME.width / 2) * unit.x,
        y: center.y + (y - SPRITE_FRAME.height / 2) * unit.y,
        scale: scale * unit.y,
        // the tile's, so that a plume stays the same one from one turn to the next
        seed: SEEDS_PER_TILE * tile + index,
      }));
    });
};
