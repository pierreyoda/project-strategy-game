import type { BuildingFigures, BuildingLevelMeta, BuildingTemplateMeta, SettlementHoldings } from "../session/protocol";
import { outpostsOf } from "./outposts";
import { type WorldState, tilesBetween } from "./worldState";

/**
 * What buildings come to where they stand: a settlement, or the technologies of a nation, may have them cost, make or
 * take something else.
 */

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

/** Something the viewer's buildings belong to, with what they come to in it. */
type Owner = { buildingFigures: Record<string, BuildingFigures[]> };

/**
 * What one of the viewer's buildings belongs to: its settlement, or else what the nation has out of any. `null` for a
 * rival's.
 */
export const ownerOf = (world: WorldState, building: number): Owner | null => {
  const outposts = outpostsOf(world.meta);
  const owners = [...heldOf(world).map(({ holdings }) => holdings), ...(outposts ? [outposts] : [])];
  return owners.find(({ buildings }) => buildings.some(({ id }) => id === building)) ?? null;
};

/** A template's levels as an owner has them, or as the scenario defines them for none. */
export const levelsIn = (
  owner: Owner | null,
  { id, levels }: Pick<BuildingTemplateMeta, "id" | "levels">,
): BuildingLevelMeta[] => {
  const own = owner?.buildingFigures[id];
  return own ? levels.map((level, index) => ({ ...level, ...own[index] })) : levels;
};
