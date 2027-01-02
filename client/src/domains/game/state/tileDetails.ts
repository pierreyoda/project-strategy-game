import { BUILDING_TYPE_NAMES, type SettlementStage } from "../../map/entities";
import type { OffsetCoords } from "../../map/hexMap";
import { TerrainKind, isExplored } from "../../map/terrain";
import { groundName, isForest } from "../../map/vegetation";
import { nationName, ownerColor } from "../nations";
import { RESOURCES, type Resource, type StoredResource, isStored } from "../resources";
import {
  type BuildingLevelMeta,
  BuildingState,
  type BuildingTemplateMeta,
  type DistrictOffer,
  NO_NATION,
  type OutpostLevelMeta,
  type ProjectionMeta,
  type ResourceAmounts,
  type ResourceChanges,
  TileFlags,
  TileVisibility,
} from "../session/protocol";
import { hostOf, levelsIn, ownerOf } from "./figures";
import { type GridEffect, effectOfSwitch, effectOfWorks, gridOf, powerOf } from "./grid";
import {
  type OutpostSite,
  besideWhich,
  cutOffOf,
  isSupplied,
  outpostSiteOf,
  outpostTemplateOf,
  outpostsOf,
  takesOutpost,
} from "./outposts";
import { type Inhabited, inhabitedOf } from "./people";
import { DISTRICT_REACH, districtOffersOf, ringTilesOf, ringsOf } from "./rings";
import { type Lock, lockOn } from "./research";
import { type Shortfall, lackingOf, stocksOf } from "./stocks";
import { type WorldState, shownAs } from "./worldState";

/** A nation, as a tile panel names and colours it. */
export type TileNation = { nation: number; name: string; color: number };

/**
 * A building as the panels show it: its type's name rather than the template's, the sprite it is
 * drawn with, how many levels its template has - for the level pips - and its works and upkeep.
 */
export type TileBuilding = {
  id: number;
  /** Its template's ID, what an order names it by. */
  template: string | null;
  type: string | null;
  name: string;
  /** 0 while it is first being built. */
  level: number;
  sprite: string | null;
  levels: number;
  /** `BuildingState` bits. */
  state: number;
  /** Its works' turns: zero without works, and for a rival's. */
  turnsLeft: number;
  turnsTotal: number;
  /** Whether it is an outpost, which goes with no settlement. */
  outpost: boolean;
  /** The outpost it works with, by name; `null` for one that goes with none, and for a rival's. */
  beside: string | null;
  /**
   * Whether it is out of supply, or stopped with the outpost it stands beside or that opened its land. Never told
   * of a rival's.
   */
  cutOff: boolean;
};

/** The settlement standing on a tile. */
export type TileSettlement = {
  id: number;
  name: string;
  stage: SettlementStage;
  /** Whether its nation rules from it, however far it was raised. */
  capital: boolean;
};

/**
 * The settlement of the viewer's a tile goes with, being one of those it shows: the one it stands on, the one
 * its district or its building belongs to, or the one it lies next to - or beyond that, `near`.
 */
export type SettlementGround = { settlement: number; name: string; as: "seat" | "district" | "land" | "near" };

/** Works under way on a tile. */
export type TileWorks = { turnsLeft: number; turnsTotal: number };

/**
 * Everything a tile panel shows of a tile, gathered from the world's projection.
 *
 * The optional rows are what the panels are drawn for but the projection does not carry yet: a
 * deposit's quantity, a tile's movement cost and defense, its yields. The game leaves them out and
 * the panels skip what is missing; the stories fill them in.
 */
export type TileDetails = {
  /** Row-major tile index. */
  index: number;
  coords: OffsetCoords;
  /** `null` while the tile is unexplored. */
  terrain: TerrainKind | null;
  /** The terrain's name, or the forest's over it: "Forest", "Forested hills". */
  terrainName: string;
  /** Whether a forest grows on the tile, as far as the viewer knows. */
  forest?: boolean;
  /** In meters, as last seen. */
  elevation: number;
  /** As the map draws it, see `shownAs`. */
  visibility: TileVisibility;
  owner: TileNation | null;
  /** The nation whose sphere of influence the tile lies in, when it belongs to none. */
  sphere: TileNation | null;
  settlement: TileSettlement | null;
  /** The settlement of the viewer's it goes with, if any. */
  ground: SettlementGround | null;
  /** Whether the viewer's nation supplies it: see `TileFlags.Supplied`. */
  supplied: boolean;
  /** Whether a road goes over it, a settlement's street included. */
  road: boolean;
  hasDeposit: boolean;
  /** The building slot a settlement laid out on the tile, if any: see `slotOf`. A rival's says no turns. */
  district: { works: TileWorks | null } | null;
  /** The district a settlement of the viewer's could lay out on it, if any. */
  districtOffer: DistrictOffer | null;
  /** The settlement of the viewer's that will only once the tiles next to it are taken, by name. */
  districtLater: string | null;
  /** Whether an outpost of the viewer's can stand on it, once empty; `null` when the scenario has none. */
  outpostSite: OutpostSite | null;
  building: TileBuilding | null;
  movementCost?: number;
  /** As a share: 0.25 is +25%. */
  defense?: number;
  deposit?: TileDeposit;
  yields?: Partial<Record<Resource, number>>;
};

/** A deposit as the tile panels show it. */
export type TileDeposit = {
  resource: Resource;
  /** The stock left, 0 for a deposit that springs back instead. */
  left: number;
  /** What it recharges per turn, 0 for a stock: water's figure in place of a stock. */
  recharge?: number;
  /** 1 to 3, the simulation's reading of what is left. */
  level?: number;
  turnsLeft: number | null;
};

/** The tile's building slot, as the panels draw it. */
export type SlotView =
  | { state: "free" }
  /** No slot yet, but a settlement can lay a district out on it. Two tiles from it, an outpost may stand there too. */
  | { state: "land" }
  /** No settlement can lay a district out on it now, but an outpost can stand there, or what goes with one. */
  | { state: "open" }
  /** The district is being laid out: it takes a building once it is done. */
  | { state: "laying"; turnsLeft: number; turnsTotal: number }
  | { state: "construction"; building: TileBuilding; turnsLeft: number; turnsTotal: number }
  | { state: "built"; building: TileBuilding }
  | { state: "foreign"; owner: TileNation; building: TileBuilding | null }
  | { state: "none"; reason: string }
  | { state: "settlement"; settlement: TileSettlement };

/** A template a free slot can take, and what its first level asks. */
export type SlotOption = {
  /** What `constructBuilding` names it by. */
  template: string;
  type: string;
  /** Its first level's, for its portrait. */
  sprite: string | null;
  cost?: ResourceAmounts;
  /** What the nation's stocks lack to pay for it, left out when they can. */
  lacking?: Shortfall[];
  /** What has to be learned first, left out when nothing has. */
  lock?: Lock;
  turns?: number;
  /** Why it suits the tile, as a badge: an extractor on a deposit of what it extracts. */
  favoured?: string;
  /** Why it cannot be built there after all, for one the tile would take but for that. */
  refusal?: string;
  /** Per turn at its first level, electricity left out: see `grid`. */
  output?: ResourceAmounts;
  upkeep?: ResourceAmounts;
  /** The people it houses at its first level, left out when it houses none. */
  housing?: number;
  /** What building it does to the viewer's electricity, left out when it neither makes nor draws any. */
  grid?: GridEffect;
  /** What the nation has more room for with it, left out when that is nothing. */
  stores?: ResourceAmounts;
  /** What an outpost does at its first level. */
  outpost?: OutpostLevelMeta;
};

/** What a slot's actions cost and give, read from its templates. */
export type SlotFigures = {
  options?: SlotOption[];
  /** What goes with an outpost next to the tile, then the outposts that can stand on it, at what the next one costs. */
  outposts?: SlotOption[];
  /** What laying a district out on the tile asks, and the people it houses. */
  district?: { settlement: number; cost: ResourceAmounts; lacking?: Shortfall[]; turns: number; housing: number };
  /** Per turn, at the level the building works at. Electricity is neither: see `power`. */
  output?: ResourceAmounts;
  upkeep?: ResourceAmounts;
  /** The electricity it makes each turn at that level, or draws when negative. */
  power?: number;
  /** The people it houses at that level while it works, left out when it houses none. */
  housing?: number;
  /** What the nation has more room for at that level while it works, left out when that is nothing. */
  stores?: ResourceAmounts;
  /** What an outpost does at that level while it works. */
  outpost?: OutpostLevelMeta;
  /** Whether there is not enough electricity for it next turn. */
  short?: boolean;
  /**
   * What it makes that there is no room left for, when that is all it makes: it then leaves its materials alone.
   * Left out while it has something to do.
   */
  full?: StoredResource[];
  /** What switching it does to the viewer's electricity: off when it is on, on when it is off. */
  switched?: GridEffect;
  /** The next level's, left out at the last: the first's, for a building still going up. */
  upgrade?: {
    cost: ResourceAmounts;
    lacking?: Shortfall[];
    lock?: Lock;
    turns: number;
    /** What the building would come to at that level, each turn. */
    output?: ResourceAmounts;
    upkeep?: ResourceAmounts;
    power: number;
    housing?: number;
    stores?: ResourceAmounts;
    outpost?: OutpostLevelMeta;
    grid?: GridEffect;
  };
  /** What the works under way were paid. */
  spent?: ResourceAmounts;
  /** What cancelling them would give back. Nothing cancels in the simulation yet. */
  refund?: ResourceAmounts;
  /** The turn at the end of which the works under way complete. */
  endsTurn?: number;
  /** What a settlement of the viewer's takes itself, its people and its buildings aside, and how it fares. */
  holding?: Inhabited & { own: ResourceChanges; dark: boolean; nextDistrict: DistrictOffer | null };
};

const WATER: readonly TerrainKind[] = [TerrainKind.DeepWater, TerrainKind.ShallowWater];
export const isWater = (terrain: TerrainKind): boolean => WATER.includes(terrain);

const nationOf = (world: WorldState, nation: number): TileNation | null =>
  nation === NO_NATION
    ? null
    : {
        nation,
        name: nationName(world.meta.nations, nation),
        color: ownerColor(world.meta.nations, nation),
      };

/** Whether a nation rules from a settlement, as far as the viewer knows. */
export const isCapital = (world: WorldState, settlement: number): boolean =>
  world.meta.nations.some(({ capital }) => capital === settlement);

export const buildingName = (type: string | null): string =>
  type === null ? "Unknown building" : (BUILDING_TYPE_NAMES[type] ?? type);

/**
 * The settlement of the viewer's a tile goes with. Two whose rings overlap share tiles: a district or a
 * building goes to the one the simulation says it belongs to, and free land to the closest.
 */
export const settlementGroundOf = (world: WorldState, index: number): SettlementGround | null => {
  const own = world.meta.settlements.flatMap(({ id, name, holdings }) => {
    const tile = world.settlements.get(id)?.tile;
    return holdings && tile !== undefined ? [{ id, name, tile, holdings }] : [];
  });
  const seat = own.find(({ tile }) => tile === index);
  if (seat) {
    return { settlement: seat.id, name: seat.name, as: "seat" };
  }
  const away = new Map(ringTilesOf(world, index, DISTRICT_REACH).map(({ tile, ring }) => [tile, ring]));
  const near = own
    .filter(({ id, tile }) => (away.get(tile) ?? Infinity) <= ringsOf(world, id))
    .sort((first, second) => (away.get(first.tile) ?? 0) - (away.get(second.tile) ?? 0));
  const district = near.find(({ holdings }) => holdings.districts.some(({ tile }) => tile === index));
  const owner =
    district ??
    near.find(({ holdings }) => holdings.buildings.some(({ id }) => world.buildings.get(id)?.tile === index)) ??
    near[0];
  if (!owner) {
    return null;
  }
  const as = district ? "district" : away.get(owner.tile) === 1 ? "land" : "near";
  return { settlement: owner.id, name: owner.name, as };
};

/** How long the district on a tile still takes to lay out, for one of the viewer's own. */
const districtWorksOf = (world: WorldState, index: number): TileWorks | null => {
  const district = world.meta.settlements
    .flatMap(({ holdings }) => holdings?.districts ?? [])
    .find(({ tile }) => tile === index);
  return { turnsLeft: district?.turnsLeft ?? 0, turnsTotal: district?.turnsTotal ?? 0 };
};

/**
 * The next district of a settlement that could lay it out on the tile, one that can have it first. Only the
 * viewer's settlements have offers, so none is ever a rival's.
 */
const districtOfferOf = (world: WorldState, index: number): DistrictOffer | null => {
  const near = districtOffersOf(world).filter(({ sites }) => sites.includes(index));
  return near.find(({ terms }) => terms !== null) ?? near[0] ?? null;
};

/** The name of a settlement two tiles away that has room next to it yet: its districts go there first. */
const districtLaterOf = (world: WorldState, index: number): string | null => {
  const around = ringTilesOf(world, index, DISTRICT_REACH);
  const waiting = districtOffersOf(world).find(({ settlement, rings }) => {
    const seat = world.settlements.get(settlement)?.tile;
    return around.some(({ tile, ring }) => tile === seat && ring > rings);
  });
  return world.meta.settlements.find(({ id }) => id === waiting?.settlement)?.name ?? null;
};

const besideName = (world: WorldState, building: number): string | null => {
  const outpost = besideWhich(world, building);
  return outpost && buildingName(outpost.type);
};

/** Gather what the projection says of the tile at `index`. */
export const tileDetailsOf = (world: WorldState, index: number): TileDetails => {
  const terrain = world.terrain[index];
  const forest = isForest(world.vegetation[index]);
  const flags = world.tileFlags[index];
  const building = [...world.buildings.values()].find(({ tile }) => tile === index);
  // the richer one, on the rare tile a guarantee laid a second deposit on
  const deposit = [...world.deposits.values()]
    .filter(({ tile, resource }) => tile === index && resource !== null)
    .sort((first, second) => second.level - first.level)[0];
  const settlement = [...world.settlements.values()].find(({ tile }) => tile === index);
  const coords = { col: index % world.columns, row: Math.floor(index / world.columns) };
  return {
    index,
    coords,
    terrain: isExplored(terrain) ? terrain : null,
    terrainName: isExplored(terrain) ? groundName(terrain, forest) : "Unexplored",
    forest,
    elevation: world.elevations[index],
    visibility: shownAs(world, index),
    owner: nationOf(world, world.tileOwner[index]),
    sphere: nationOf(world, world.tileSphere[index]),
    settlement: settlement
      ? {
          id: settlement.id,
          name: world.meta.settlements.find(({ id }) => id === settlement.id)?.name ?? "Settlement",
          stage: settlement.stage as SettlementStage,
          capital: isCapital(world, settlement.id),
        }
      : null,
    ground: settlementGroundOf(world, index),
    supplied: isSupplied(world, index),
    road: world.tileRoads[index] !== 0,
    hasDeposit: (flags & TileFlags.Deposit) !== 0,
    district:
      (flags & TileFlags.District) !== 0
        ? { works: (flags & TileFlags.DistrictWorks) !== 0 ? districtWorksOf(world, index) : null }
        : null,
    districtOffer: districtOfferOf(world, index),
    districtLater: districtLaterOf(world, index),
    outpostSite: outpostSiteOf(world, index),
    deposit:
      deposit && deposit.resource
        ? {
            resource: deposit.resource,
            left: deposit.quantity,
            recharge: deposit.recharge,
            level: deposit.level,
            turnsLeft: deposit.turnsLeft,
          }
        : undefined,
    building: building
      ? {
          id: building.id,
          template: building.template,
          type: building.type,
          name: buildingName(building.type),
          level: building.level,
          sprite: building.sprite,
          levels: building.levels,
          state: building.state,
          turnsLeft: building.turnsLeft,
          turnsTotal: building.turnsTotal,
          outpost: outpostTemplateOf(world.meta, building.template) !== undefined,
          beside: besideName(world, building.id),
          cutOff: cutOffOf(world.meta).has(building.id),
        }
      : null,
  };
};

/** Why no settlement can lay a district out on empty land, `null` for land too far from any. */
const noDistrictOn = ({ districtOffer, districtLater }: TileDetails): string | null => {
  if (districtOffer?.refusal) {
    return `No district can be laid out here: ${districtOffer.refusal}.`;
  }
  return districtLater && `The tiles next to ${districtLater} come first for its districts.`;
};

/**
 * The state of a tile's building slot, for the panels to draw.
 *
 * Presentation only: the simulation judges every order. What is here mirrors its rules - a nation
 * builds on its own land, never on water, one building to a tile; an extractor on its deposit, and
 * anything else on a district laid out, on nobody's land as well, which it claims; but for an outpost, and what
 * goes with one, which stand on empty ground two tiles or more away - so that the panel only offers what an order
 * would be accepted for.
 */
export const slotOf = (details: TileDetails, viewer: number): SlotView => {
  if (details.terrain === null) {
    return { state: "none", reason: "Nothing is known of this tile yet." };
  }
  if (details.settlement) {
    return { state: "settlement", settlement: details.settlement };
  }
  if (details.owner && details.owner.nation !== viewer) {
    return { state: "foreign", owner: details.owner, building: details.building };
  }
  const building = details.building;
  if (building) {
    return (building.state & BuildingState.UnderConstruction) !== 0
      ? { state: "construction", building, turnsLeft: building.turnsLeft, turnsTotal: building.turnsTotal }
      : { state: "built", building };
  }
  if (isWater(details.terrain)) {
    return { state: "none", reason: "Nothing can be built on water." };
  }
  const site = details.outpostSite;
  if (details.district?.works) {
    return { state: "laying", ...details.district.works };
  }
  if (details.owner && (details.district || (details.deposit?.level ?? 0) > 0)) {
    return { state: "free" };
  }
  if (details.districtOffer?.terms) {
    return { state: "land" };
  }
  if (takesOutpost(site)) {
    return { state: "open" };
  }
  const noDistrict = noDistrictOn(details);
  if (noDistrict !== null) {
    return {
      state: "none",
      reason: site ? `${noDistrict} Nor can an outpost stand here: ${site.refusal}.` : noDistrict,
    };
  }
  if (site) {
    return { state: "none", reason: `No outpost can stand here: ${site.refusal}.` };
  }
  return {
    state: "none",
    reason: details.owner
      ? "This far from a settlement, only an extractor on its deposit can be built."
      : "Only the nation's own land can be built on.",
  };
};

/** Figures without the electricity, which the panels tell apart: a balance, not something to add to. */
const withoutPower = (amounts: ResourceAmounts | undefined): ResourceAmounts | undefined =>
  amounts && Object.fromEntries(Object.entries(amounts).filter(([resource]) => resource !== "electricity"));

/** The sum of two costs. */
const costsTogether = (first: ResourceAmounts, second: ResourceAmounts): ResourceAmounts => {
  const total = { ...first };
  for (const [resource, amount] of Object.entries(second) as [Resource, number][]) {
    total[resource] = (total[resource] ?? 0) + amount;
  }
  return total;
};

/** What the viewer's stocks lack to pay for something, left out when they can. */
const lackingFor = (meta: ProjectionMeta, cost: ResourceAmounts): { lacking?: Shortfall[] } => {
  const lacking = lackingOf(cost, stocksOf(meta, meta.viewer));
  return lacking.length > 0 ? { lacking } : {};
};

/** What keeps the viewer's nation from a level of a building, left out when nothing does. */
const lockFor = (meta: ProjectionMeta, template: string, level: number): { lock?: Lock } => {
  const lock = lockOn(meta, { type: "building", template, level });
  return lock ? { lock } : {};
};

/** What a template asks and gives at its first level, `surcharge` added to its price, as the panels offer it. */
const optionOf = (
  { id, type, levels: [first] }: Pick<BuildingTemplateMeta, "id" | "type" | "levels">,
  meta: ProjectionMeta,
  surcharge: ResourceAmounts = {},
): SlotOption => {
  const cost = costsTogether(first?.cost ?? {}, surcharge);
  return {
    template: id,
    type,
    sprite: first?.sprite ?? null,
    cost,
    ...lackingFor(meta, cost),
    ...lockFor(meta, id, 1),
    turns: first?.turns ?? 0,
    output: withoutPower(first?.production),
    upkeep: withoutPower(first?.maintenance),
    housing: first?.housing || undefined,
    ...storesOf(first),
    grid: effectOfWorks(gridOf(meta, meta.viewer), powerOf(first)),
  };
};

/** What a level stores, left out when it stores nothing. */
const storesOf = (level: BuildingLevelMeta | undefined): { stores?: ResourceAmounts } =>
  level && Object.keys(level.stores).length > 0 ? { stores: level.stores } : {};

/**
 * What a level makes that there is no room left for, like `Shift::with_room_in` in the `core` crate; left out while
 * there is some for any of it. A stock at its limit still has room when the turn uses some of it: it then gains some.
 */
const fullOf = (meta: ProjectionMeta, level: BuildingLevelMeta | undefined): { full?: StoredResource[] } => {
  const stocks = stocksOf(meta, meta.viewer);
  const makes = RESOURCES.filter(isStored).filter((resource) => (level?.production[resource] ?? 0) > 0);
  const full = makes.every((resource) => {
    const { quantity, limit, income } = stocks[resource];
    return limit !== null && quantity >= limit && income === 0;
  });
  const others = powerOf(level) > 0 || level?.housing || level?.production.research;
  return makes.length > 0 && full && !others ? { full: makes } : {};
};

/** What can stand beside an outpost next to a tile, and why not for what cannot. */
const besideOptionsOf = (world: WorldState, { outpostSite }: TileDetails): SlotOption[] =>
  (outpostSite?.beside ?? []).flatMap(({ template, refusal }) => {
    const defined = world.meta.buildingTemplates.find(({ id }) => id === template);
    const levels = defined && levelsIn(outpostsOf(world.meta), defined);
    return levels ? [{ ...optionOf({ ...defined, levels }, world.meta), ...(refusal !== null && { refusal }) }] : [];
  });

/** The outposts that can stand on a tile, each at its template's price and what those there are already add. */
const outpostOptionsOf = (world: WorldState, { outpostSite }: TileDetails): SlotOption[] => {
  const own = outpostsOf(world.meta);
  if (outpostSite?.refusal !== null || !own?.surcharge) {
    return [];
  }
  const { surcharge } = own;
  return world.meta.buildingTemplates.flatMap((template) => {
    const levels = template.lair ? [] : levelsIn(own, template);
    const outpost = levels[0]?.outpost;
    return outpost ? [{ ...optionOf({ ...template, levels }, world.meta, surcharge), outpost }] : [];
  });
};

/** The turn at the end of which works complete: their last is the one they reach 1 on. */
const endsTurnOf = (world: WorldState, turnsLeft: number): number => world.meta.turn + turnsLeft - 1;

/**
 * What a slot's actions cost and give, read from the templates the meta carries, as the settlement a building
 * belongs to - or would - has them.
 *
 * A free slot offers every template the tile can take: an extractor only on a deposit of what it
 * extracts, with something left. Land without a district offers one, a deposit's tile included - for
 * a deposit nothing extracts, that is all it can be used for. A building shows its level's output and upkeep, and the next
 * level's cost; works under way, what they were paid and when they complete. Whatever changes the viewer's
 * electricity says to what.
 */
export const slotFiguresOf = (world: WorldState, details: TileDetails, slot: SlotView): SlotFigures => {
  const templates = world.meta.buildingTemplates;
  const grid = gridOf(world.meta, world.meta.viewer);
  const terms = details.districtOffer?.terms;
  const district =
    terms && details.districtOffer && !details.district
      ? {
          settlement: details.districtOffer.settlement,
          ...terms,
          ...lackingFor(world.meta, terms.cost),
          housing: details.districtOffer.housing,
        }
      : undefined;
  const outposts = () => [...besideOptionsOf(world, details), ...outpostOptionsOf(world, details)];
  if (slot.state === "land") {
    return { district, ...(takesOutpost(details.outpostSite) && { outposts: outposts() }) };
  }
  if (slot.state === "open") {
    return { outposts: outposts() };
  }
  if (slot.state === "settlement") {
    const holdings = world.meta.settlements.find(({ id }) => id === slot.settlement.id)?.holdings;
    const nextDistrict = districtOffersOf(world).find(({ settlement }) => settlement === slot.settlement.id);
    const inhabited = inhabitedOf(world.meta, slot.settlement.id);
    return holdings && inhabited
      ? {
          holding: {
            ...inhabited,
            own: holdings.own,
            dark: grid.dark.includes(slot.settlement.id),
            nextDistrict: nextDistrict ?? null,
          },
        }
      : {};
  }
  if (slot.state === "laying") {
    return { endsTurn: endsTurnOf(world, slot.turnsLeft) };
  }
  if (slot.state === "free") {
    const deposit = details.deposit;
    const host = hostOf(world, details.index);
    // anything but an extractor needs the district
    const takes = (resource: Resource | null) =>
      resource === null ? details.district !== null : deposit?.resource === resource && (deposit.level ?? 0) > 0;
    return {
      district,
      options: templates
        .filter(({ deposit, beside, levels: [first] }) => takes(deposit) && beside === null && !first?.outpost)
        .map((template) => ({
          ...optionOf({ ...template, levels: levelsIn(host, template) }, world.meta),
          favoured: template.deposit === null ? undefined : "Deposit",
        })),
    };
  }
  if (slot.state !== "construction" && slot.state !== "built") {
    return {};
  }

  const { building } = slot;
  const template = templates.find(({ id }) => id === building.template);
  if (!template) {
    return {};
  }
  // level n is `levels[n - 1]`: the one it works at, and the next one, which works target
  const levels = levelsIn(ownerOf(world, building.id), template);
  const current = levels[building.level - 1];
  const next = levels[building.level];
  const underWay = building.turnsTotal > 0;
  const on = (building.state & BuildingState.SwitchedOff) === 0;
  // an upkeep unpaid already takes it off the grid, and so does being cut off: switching it off would change nothing
  const unpaid = (building.state & BuildingState.Halted) !== 0;
  const power = powerOf(current);
  return {
    output: withoutPower(current?.production),
    upkeep: withoutPower(current?.maintenance),
    power,
    housing: current?.housing || undefined,
    ...storesOf(current),
    ...(current?.outpost && { outpost: current.outpost }),
    short: grid.short.includes(building.id),
    ...fullOf(world.meta, current),
    switched: unpaid || building.cutOff ? undefined : effectOfSwitch(grid, power, !on),
    // switched off or cut off, it counts for nothing whatever its level
    upgrade: next && {
      cost: next.cost,
      ...lackingFor(world.meta, next.cost),
      ...lockFor(world.meta, template.id, building.level + 1),
      turns: next.turns,
      output: withoutPower(next.production),
      upkeep: withoutPower(next.maintenance),
      power: powerOf(next),
      housing: next.housing || undefined,
      ...storesOf(next),
      ...(next.outpost && { outpost: next.outpost }),
      grid: on && !building.cutOff ? effectOfWorks(grid, powerOf(next) - power) : undefined,
    },
    spent: underWay ? next?.cost : undefined,
    endsTurn: underWay ? endsTurnOf(world, building.turnsLeft) : undefined,
  };
};

/** A tile as the inspector and the settlement dock are given it. */
export type TileView = { details: TileDetails; slot: SlotView; figures: SlotFigures };

export const tileViewOf = (world: WorldState, index: number, viewer: number): TileView => {
  const details = tileDetailsOf(world, index);
  const slot = slotOf(details, viewer);
  return { details, slot, figures: slotFiguresOf(world, details, slot) };
};
