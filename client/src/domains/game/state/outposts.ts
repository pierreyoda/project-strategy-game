import {
  type BuildingLevelMeta,
  BuildingState,
  type OutpostsMeta,
  type ProjectionMeta,
  type ResourceChanges,
  TileFlags,
  TileVisibility,
} from "../session/protocol";
import { payrollOf } from "./divisions";
import { type BuildingView, type UnitView, type WorldState, neighborsOf } from "./worldState";

/** What the viewer has out of its settlements, `null` before a game and for a viewer that is not a nation. */
export const outpostsOf = (meta: ProjectionMeta | null): OutpostsMeta | null =>
  meta?.nations.find(({ id }) => id === meta.viewer)?.outposts ?? null;

/** The viewer's buildings that are cut off, by ID: its outposts out of supply, and what stops with them. */
export const cutOffOf = (meta: ProjectionMeta | null): ReadonlySet<number> => new Set(outpostsOf(meta)?.cutOff);

/** The first level of an outpost's template, `undefined` for any other building's: an order names them apart. */
export const outpostTemplateOf = (meta: ProjectionMeta, template: string | null): BuildingLevelMeta | undefined => {
  const first = meta.buildingTemplates.find(({ id }) => id === template)?.levels[0];
  return first?.outpost ? first : undefined;
};

/** What the viewer's outposts change of each resource next turn, all together. */
export const outpostChangesOf = (meta: ProjectionMeta | null): ResourceChanges => {
  const total: ResourceChanges = {};
  for (const { changes } of outpostsOf(meta)?.buildings ?? []) {
    for (const [resource, change] of Object.entries(changes) as [keyof ResourceChanges, number][]) {
      total[resource] = (total[resource] ?? 0) + change;
    }
  }
  return total;
};

/** A building that goes with an outpost next to a tile: `refusal` says why it cannot stand there, `null` when it can. */
export type BesideSite = { template: string; refusal: string | null };

/** Whether an outpost can stand on a tile: `refusal` says why not, `null` when nothing is in the way. */
export type OutpostSite = {
  refusal: string | null;
  /** What goes with the viewer's outposts next to it, which is none of them itself. */
  beside: BesideSite[];
};

/**
 * Whether the viewer can have an outpost on an empty tile, `null` when the scenario has none.
 *
 * Presentation only, like `slotOf`, which rules water, a rival's land and what is built on out: it mirrors
 * `outposts::site_refusal` in the `core` crate, for the panel to offer what an order would be accepted for.
 * Out of sight comes first here too, so that nothing is said of what may stand on a tile nobody watches.
 * What goes with an outpost next to the tile takes the same ground: see `outposts::host_for`.
 */
export const outpostSiteOf = (world: WorldState, index: number): OutpostSite | null => {
  const offer = outpostsOf(world.meta);
  if (!offer || !world.meta.buildingTemplates.some(({ lair, levels: [first] }) => !lair && first?.outpost)) {
    return null;
  }
  const refusal = refusalOf(world, index);
  const beside = besideOf(world, index, offer).map((site) => ({ ...site, refusal: refusal ?? site.refusal }));
  return { refusal: refusal ?? offer.refusal, beside };
};

/** Whether a tile takes an outpost, or what goes with one next to it. */
export const takesOutpost = (site: OutpostSite | null): boolean =>
  site !== null && (site.refusal === null || site.beside.some(({ refusal }) => refusal === null));

/** What goes with the viewer's outposts next to a tile, one of each kind to an outpost. */
const besideOf = (world: WorldState, index: number, { hosts }: OutpostsMeta): BesideSite[] => {
  const around = neighborsOf(world, index);
  const own = [...world.buildings.values()].filter(
    ({ owner, tile }) => owner === world.meta.viewer && around.includes(tile),
  );
  return world.meta.buildingTemplates.flatMap(({ id: template, beside }) => {
    const outposts = own.filter((building) => beside !== null && building.template === beside);
    if (outposts.length === 0) {
      return [];
    }
    const built = outposts.filter(({ state }) => (state & BuildingState.UnderConstruction) === 0);
    const taken = (outpost: number) =>
      Object.entries(hosts).some(
        ([id, host]) => host === outpost && world.buildings.get(Number(id))?.template === template,
      );
    const refusal =
      built.length === 0
        ? "the outpost next to the tile is still being built"
        : built.every(({ id }) => taken(id))
          ? "the outpost next to the tile has one already"
          : null;
    return [{ template, refusal }];
  });
};

/** The viewer's outpost a building works with, `null` for one that goes with none. */
export const besideWhich = (world: WorldState, building: number): BuildingView | null => {
  const host = outpostsOf(world.meta)?.hosts[building];
  return (host === undefined ? null : world.buildings.get(host)) ?? null;
};

const refusalOf = (world: WorldState, index: number): string | null => {
  if (world.visibility[index] !== TileVisibility.Visible) {
    return "it is out of sight";
  }
  const around = neighborsOf(world, index);
  if ([...world.settlements.values()].some(({ tile }) => around.includes(tile))) {
    return "a settlement is next to it";
  }
  if ((world.tileFlags[index] & TileFlags.District) !== 0) {
    return "a district is laid out on it";
  }
  if ([...world.deposits.values()].some(({ tile, level }) => tile === index && level > 0)) {
    return "a deposit lies under it, which an extraction node next to it would open to an extractor";
  }
  const close = [index, ...around];
  if ([...world.units.values()].some(({ owner, tile }) => owner !== world.meta.viewer && close.includes(tile))) {
    return "a rival's unit is too close";
  }
  return isSupplied(world, index) ? null : "it is out of supply";
};

/** Whether the viewer's nation supplies a tile, as far as it was explored. */
export const isSupplied = (world: Pick<WorldState, "tileFlags">, index: number): boolean =>
  (world.tileFlags[index] & TileFlags.Supplied) !== 0;

/** How the supply of one of the viewer's units stands, for the panels to word. */
export type UnitSupply = {
  /** The turns it has gone without already, unpaid or out of supply: what they cost it is true now. */
  turns: number;
  /** Whether the tile it stands on is supplied: what the turn is about to find. */
  supplied: boolean;
};

export const unitSupplyOf = (world: WorldState, unit: UnitView): UnitSupply => ({
  turns: unit.turnsUnsupplied,
  supplied: isSupplied(world, unit.tile),
});

/** Something the supply lens marks on a tile, over the area in supply. */
export type SupplyMark = {
  tile: number;
  /**
   * What supply comes from, a settlement or a node at work; a building that is cut off; or a unit that goes
   * without.
   */
  kind: "source" | "cutOff" | "unit";
};

/** What a node carries nothing on in: like `outposts::able_to_work` in the `core` crate. */
const IDLE_STATES =
  BuildingState.UnderConstruction | BuildingState.Halted | BuildingState.SwitchedOff | BuildingState.Unpowered;

/** What the supply lens marks: the viewer's own alone, the supply of a rival being its own to know. */
export const supplyMarksOf = (world: WorldState): SupplyMark[] => {
  const { viewer, buildingTemplates } = world.meta;
  const cutOff = cutOffOf(world.meta);
  const marks: SupplyMark[] = [];
  for (const { owner, tile } of world.settlements.values()) {
    if (owner === viewer) {
      marks.push({ tile, kind: "source" });
    }
  }
  for (const { id, owner, tile, template, level, state } of world.buildings.values()) {
    if (owner !== viewer) {
      continue;
    }
    if (cutOff.has(id)) {
      marks.push({ tile, kind: "cutOff" });
    } else if ((state & IDLE_STATES) === 0) {
      const does = buildingTemplates.find(({ id }) => id === template)?.levels[level - 1]?.outpost;
      if (does && does.supply !== null) {
        marks.push({ tile, kind: "source" });
      }
    }
  }
  const unpaid = payrollOf(world.meta).unpaid;
  for (const { id, owner, tile, turnsUnsupplied } of world.units.values()) {
    // one that went unpaid counts the same turns, for want of credits rather than of supply
    const without = turnsUnsupplied > 0 && !unpaid.includes(id);
    if (owner === viewer && (without || !isSupplied(world, tile))) {
      marks.push({ tile, kind: "unit" });
    }
  }
  return marks;
};
