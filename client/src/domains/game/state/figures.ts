import type { BuildingLevelMeta, BuildingTemplateMeta, SettlementHoldings } from "../session/protocol";
import { type WorldState, tilesBetween } from "./worldState";

/** What buildings come to where they stand: a settlement may have them cost, make or take something else. */

/** One of the viewer's settlements, with what belongs to it. */
type Held = { id: number; holdings: SettlementHoldings };

const heldOf = ({ meta }: WorldState): Held[] =>
  meta.settlements.flatMap(({ id, holdings }) => (holdings ? [{ id, holdings }] : []));

/**
 * The settlement of the viewer's a building put up on a tile would belong to, as the simulation rules: the one
 * whose district it is, or else the nearest - that of an extractor, which needs no district.
 */
export const hostOf = (world: WorldState, tile: number): SettlementHoldings | null => {
  const held = heldOf(world);
  const laidOut = held.find(({ holdings }) => holdings.districts.some((district) => district.tile === tile));
  if (laidOut) {
    return laidOut.holdings;
  }
  const away = ({ id }: Held) => {
    const seat = world.settlements.get(id)?.tile;
    return seat === undefined ? Infinity : tilesBetween(world, seat, tile);
  };
  const [nearest] = held.sort((first, second) => away(first) - away(second) || first.id - second.id);
  return nearest?.holdings ?? null;
};

/** The settlement of the viewer's a building belongs to: none for an outpost, nor for a rival's. */
export const ownerOf = (world: WorldState, building: number): SettlementHoldings | null =>
  heldOf(world).find(({ holdings }) => holdings.buildings.some(({ id }) => id === building))?.holdings ?? null;

/** A template's levels as a settlement has them, or as the scenario defines them for none. */
export const levelsIn = (
  settlement: Pick<SettlementHoldings, "buildingFigures"> | null,
  { id, levels }: Pick<BuildingTemplateMeta, "id" | "levels">,
): BuildingLevelMeta[] => {
  const own = settlement?.buildingFigures[id];
  return own ? levels.map((level, index) => ({ ...level, ...own[index] })) : levels;
};
