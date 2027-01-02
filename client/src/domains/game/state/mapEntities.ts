import type { MapConstruction } from "../../map/constructions";
import {
  DISTRICT_SPRITE,
  GARRISONED_SETTLEMENT,
  type MapEntity,
  SETTLEMENT_SPRITES,
  SETTLEMENT_TOKENS,
  buildingDrawing,
  garrisonPlacement,
  unitDrawing,
} from "../../map/entities";
import { ownerColor } from "../nations";
import { BuildingState, TileFlags, TileVisibility } from "../session/protocol";
import { isDisabled } from "./buildings";
import { canStillAct } from "./combat";
import { cutOffOf } from "./outposts";
import { roadsOf } from "./roads";
import { type WorldState, shownAs } from "./worldState";

/**
 * What the map renderer draws of a world, as the `map` domain wants it.
 *
 * The translation is all this is: the stage and the level come from the simulation, the color from
 * the nation table, and nothing here decides either. Fog is not applied per entity - the overlay
 * paints over the entity layer, so a settlement the viewer is no longer watching dims with the
 * ground it stands on.
 *
 * Districts come first, buildings next and units last: a district is ground marked out, the
 * simulation can still raise an extractor on its settlement's tile, a unit stands on whatever it
 * stands on, and the draw order keeps the list's order on a tile, so the settlement covers its
 * buildings and a unit covers all of them (see `inDrawOrder`). In a settlement, a unit is drawn smaller
 * and in front of it, so that both show. The ids of the four sets overlap, so a district's, a building's
 * and a unit's are offset past any settlement's.
 */
export const mapEntitiesOf = (world: WorldState): MapEntity[] => {
  const entities: MapEntity[] = [];
  const { nations } = world.meta;
  world.tileFlags.forEach((flags, tile) => {
    // an empty district only: a building on it draws its own ground works
    if ((flags & TileFlags.District) === 0 || (flags & (TileFlags.Building | TileFlags.Settlement)) !== 0) {
      return;
    }
    entities.push({
      id: DISTRICT_ID_OFFSET + tile,
      tile,
      sprite: DISTRICT_SPRITE,
      token: null,
      tint: ownerColor(nations, world.tileOwner[tile]),
      // still being laid out: faded, like a building going up
      ghost: (flags & TileFlags.DistrictWorks) !== 0,
    });
  });
  // a counter or a settlement is drawn over the building of its tile, chimneys and all
  const covered = new Set([...world.settlements.values(), ...world.units.values()].map(({ tile }) => tile));
  const occupied = new Set([...world.units.values()].map(({ tile }) => tile));
  const garrisoned = new Set([...world.settlements.values()].map(({ tile }) => tile).filter((it) => occupied.has(it)));
  // what stands on the tile of a guarded settlement moves with it, and stays covered
  const placement = (tile: number) => (garrisoned.has(tile) ? { placement: GARRISONED_SETTLEMENT } : {});
  const cutOff = cutOffOf(world.meta);
  for (const { id, tile, owner, sprite, level, state } of world.buildings.values()) {
    const drawing = buildingDrawing(sprite, level);
    if (drawing) {
      const ghost = (state & BuildingState.UnderConstruction) !== 0;
      const disabled = isDisabled({ state, cutOff: cutOff.has(id) });
      entities.push({
        id: BUILDING_ID_OFFSET + id,
        tile,
        ...drawing,
        ...placement(tile),
        tint: ownerColor(nations, owner),
        // still going up: faded, a rival's as much as the viewer's - scaffolding shows from afar
        ghost,
        disabled,
        // seen at work: what the viewer last saw of a tile in the fog says nothing of what goes on there
        emits: !ghost && !disabled && shownAs(world, tile) === TileVisibility.Visible && !covered.has(tile),
      });
    }
  }
  for (const { id, tile, owner, stage } of world.settlements.values()) {
    entities.push({
      id,
      tile,
      sprite: SETTLEMENT_SPRITES[stage],
      token: SETTLEMENT_TOKENS[stage],
      ...placement(tile),
      tint: ownerColor(nations, owner),
    });
  }
  for (const unit of world.units.values()) {
    const { id, tile, owner, type, strength, tier } = unit;
    const drawing = unitDrawing(type);
    if (drawing) {
      entities.push({
        id: UNIT_ID_OFFSET + id,
        tile,
        ...drawing,
        ...(garrisoned.has(tile) && { placement: garrisonPlacement(type) }),
        tint: ownerColor(nations, owner),
        strength,
        chevrons: tier?.chevrons,
        // a rival's turn is over whatever it has left
        spent: owner === world.meta.viewer && !canStillAct(world, unit),
      });
    }
  }
  return entities;
};

/**
 * The works the construction overlay draws the progress of: the viewer's own constructions, upgrades
 * and roads. A rival's are sent with no turns - only that they are under way, which `mapEntitiesOf`
 * shows - so there is no progress of theirs to draw.
 */
export const constructionsOf = (world: WorldState): MapConstruction[] => [
  ...[...world.buildings.values()]
    .filter(({ turnsTotal }) => turnsTotal > 0)
    .map(({ id, tile, turnsLeft, turnsTotal }) => ({ id, tile, turnsLeft, turnsTotal })),
  // a settlement being raised to its next level
  ...world.meta.settlements.flatMap(({ id, holdings }) => {
    const tile = world.settlements.get(id)?.tile;
    return holdings && holdings.turnsTotal > 0 && tile !== undefined
      ? [{ id: SETTLEMENT_WORKS_OFFSET + id, tile, turnsLeft: holdings.turnsLeft, turnsTotal: holdings.turnsTotal }]
      : [];
  }),
  // a road being laid, on the tile it has reached
  ...(roadsOf(world.meta)?.works ?? []).map(({ front, turnsLeft, turnsTotal }, index) => ({
    id: ROAD_WORKS_OFFSET + index,
    tile: front,
    turnsLeft,
    turnsTotal,
  })),
];

/** Keep the sets' entity ids apart: each is a dense index from 0 in the simulation, a tile's for a district. */
const BUILDING_ID_OFFSET = 1 << 24;
const UNIT_ID_OFFSET = 2 << 24;
const DISTRICT_ID_OFFSET = 3 << 24;
/** Keep a settlement's works apart from a building's, which go by the building's id. */
const SETTLEMENT_WORKS_OFFSET = 1 << 24;
/** And a road's, which go by their order. */
const ROAD_WORKS_OFFSET = 2 << 24;
