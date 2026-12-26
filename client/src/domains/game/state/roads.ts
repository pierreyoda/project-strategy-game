import { BUILDING_TYPE_NAMES } from "../../map/entities";
import type { RoadSketch } from "../../map/roadSketch";
import {
  RESOURCES,
  RESOURCE_NAMES,
  type ResourceStock,
  type StoredResource,
  formatQuantity,
  isStored,
} from "../resources";
import {
  HALF_POINTS,
  type ProjectionMeta,
  type ResourceAmounts,
  RoadGround,
  type RoadPlan,
  type RoadsMeta,
} from "../session/protocol";
import type { RoadToolState } from "./roadTool.svelte";
import type { WorldState } from "./worldState";

/** The key taking the road tool out and putting it away, as its tooltip shows it. */
export const ROAD_HOTKEY = "B";

/** Whether a key press is the road tool's: read as `lensForKey` reads the lenses'. */
export const isRoadKey = (event: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey">): boolean =>
  !event.ctrlKey && !event.metaKey && !event.altKey && event.key.toUpperCase() === ROAD_HOTKEY;

/** What laying roads asks of the viewer, and the ones it has under way; `null` when the scenario has none to lay. */
export const roadsOf = (meta: ProjectionMeta | null): RoadsMeta | null =>
  meta?.nations.find(({ id }) => id === meta.viewer)?.roads ?? null;

/** What is left to lay of each road of the viewer's, from the tile it has reached. */
export const roadWorksOf = (meta: ProjectionMeta | null): (readonly number[])[] =>
  roadsOf(meta)?.works.map(({ path }) => path) ?? [];

/** One list for every sketch without a road, for the map not to draw itself again for a new empty one. */
const NO_TILES: readonly number[] = [];

const REFUSED_GROUND: Partial<Record<RoadGround, Omit<NonNullable<RoadSketch["refused"]>, "tile">>> = {
  [RoadGround.Mountains]: { text: "No road over mountains", icon: "mountain" },
  [RoadGround.Water]: { text: "No road over water" },
  [RoadGround.RivalLand]: { text: "No road over a rival's land" },
  [RoadGround.Unexplored]: { text: "Not explored yet" },
};

const capitalized = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** The mountains the viewer knows of, for the map to strike them out: apart, for it to do so once. */
export const mountainsOf = ({ ground }: Pick<RoadToolState, "ground">): number[] =>
  [...(ground ?? [])].flatMap((kind, tile) => (kind === RoadGround.Mountains ? [tile] : []));

/** What the map draws while the tool is out, `null` while it is not. */
export const roadSketchOf = (
  { on, start, end, plan, refusal, barred }: RoadToolState,
  mountains: readonly number[],
): RoadSketch | null => {
  if (!on) {
    return null;
  }
  const under = barred && REFUSED_GROUND[barred.ground];
  return {
    barred: mountains,
    start,
    path: plan?.path ?? NO_TILES,
    tag: plan && { tiles: plan.tiles, turns: plan.turns },
    refused: under
      ? { tile: barred.tile, ...under }
      : refusal !== null && end !== null
        ? { tile: end, text: capitalized(refusal) }
        : null,
  };
};

/** What a tile is called in the road bar: the settlement or the building on it, or where it is. */
export const placeName = (world: WorldState, tile: number): string => {
  const settlement = [...world.settlements.values()].find((settlement) => settlement.tile === tile);
  if (settlement) {
    return world.meta.settlements.find(({ id }) => id === settlement.id)?.name ?? "the settlement";
  }
  const type = [...world.buildings.values()].find((building) => building.tile === tile)?.type;
  const building = type ? BUILDING_TYPE_NAMES[type] : undefined;
  return building
    ? `the ${building.toLowerCase()}`
    : `tile ${tile % world.columns}, ${Math.floor(tile / world.columns)}`;
};

/** The road being drawn, as the bar under the map tells of it. */
export type RoadDraft = {
  /** From where to where, as far as both are known. */
  title: string;
  /** What to do next, or why there is no road. */
  hint: string;
  /** Whether that hint is a refusal. */
  refused: boolean;
  road: {
    tiles: number;
    turns: number;
    cost: ResourceAmounts;
    /** Movement points all along it, before and after. */
    walk: { before: number; after: number };
    /** Why it cannot be ordered: what it costs is not there. */
    unaffordable: string | null;
  } | null;
};

/** What the viewer is short of for a road, `null` when it can pay for it. */
const shortOf = (cost: ResourceAmounts, stocks: Record<StoredResource, ResourceStock>): string | null => {
  const missing = RESOURCES.filter(isStored).flatMap((resource) => {
    const lacking = (cost[resource] ?? 0) - stocks[resource].quantity;
    return lacking > 0 ? [`${formatQuantity(lacking)} more ${RESOURCE_NAMES[resource].toLowerCase()}`] : [];
  });
  return missing.length > 0 ? `It takes ${missing.join(" and ")}` : null;
};

const roadOf = (plan: RoadPlan, stocks: Record<StoredResource, ResourceStock>): RoadDraft["road"] => ({
  tiles: plan.tiles,
  turns: plan.turns,
  cost: plan.cost,
  walk: { before: plan.walkBefore / HALF_POINTS, after: plan.walkAfter / HALF_POINTS },
  unaffordable: shortOf(plan.cost, stocks),
});

export const roadDraftOf = (
  world: WorldState,
  { start, plan, refusal }: RoadToolState,
  stocks: Record<StoredResource, ResourceStock>,
): RoadDraft => {
  if (start === null) {
    return {
      title: "Nothing planned",
      hint: "Pick where it starts: a settlement, a building, an outpost or another road.",
      refused: false,
      road: null,
    };
  }
  const from = placeName(world, start);
  const last = plan?.path.at(-1);
  return {
    title: plan && last !== undefined ? `${capitalized(from)} to ${placeName(world, last)}` : `From ${from}`,
    hint: refusal === null ? "Point at where it goes." : `${capitalized(refusal)}.`,
    refused: refusal !== null,
    road: plan && roadOf(plan, stocks),
  };
};

/** What the tool waits for, in the line under the map: what a click does. */
export const roadHint = ({ start, settled }: RoadToolState): string => {
  if (start === null) {
    return "Click a settlement, a building, an outpost or a road to start from it · Esc to leave";
  }
  return settled
    ? "Click another tile to end it there instead · Esc to drop it"
    : "Click a tile to end the road there · Shift-click to make it pass by one · Esc to drop it";
};
