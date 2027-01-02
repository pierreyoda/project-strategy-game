import { TerrainKind, type UNKNOWN_TERRAIN } from "../../map/terrain";
import { Vegetation } from "../../map/vegetation";
import { RESOURCES, type StoredResource, isStored } from "../resources";
import {
  type AlertMeta,
  type BuildingLevelMeta,
  type CombatMeta,
  type TierBonuses,
  type TierMeta,
  type DistrictOffer,
  type GoodMeta,
  type GridMeta,
  HALF_POINTS,
  type LairMeta,
  type LastingMeta,
  type MarketMeta,
  type NationMeta,
  type OutpostLevelMeta,
  type OutpostsMeta,
  type PayrollMeta,
  type ProjectionMeta,
  type PeopleMeta,
  type RaidMeta,
  type ResearchMeta,
  type ResourceAmounts,
  type RoadsMeta,
  type SettlementHoldings,
  type SettlementLevelMeta,
  type SettlementMeta,
  SettlementStage,
  type TechnologyMeta,
  TileFlags,
  TileVisibility,
  type WaitingEvent,
  type WorldSnapshotData,
} from "../session/protocol";
import { NO_GRID } from "./grid";
import { type WorldState, applyProjection } from "./worldState";

/** Small worlds for the tests of what the panels are told, projected as a game's are. */

export const VIEWER = 0;
export const RIVAL = 1;
const NOBODY = 0xffff;

const level = (
  cost: ResourceAmounts,
  turns: number,
  production: ResourceAmounts,
  electricity?: number,
): BuildingLevelMeta => ({
  sprite: "",
  cost,
  turns,
  maintenance: electricity ? { credits: turns, electricity } : { credits: turns },
  production,
  housing: 0,
  stores: {},
  outpost: null,
});

/** The templates' indices, as a test tile's building names them. */
export const MINE = 0;
export const PLANT = 1;
export const POST = 2;
export const NODE = 3;
export const SILO = 4;
export const CAMP = 5;

/** An outpost that only watches, unless told otherwise. */
const does = (overrides: Partial<OutpostLevelMeta> = {}): OutpostLevelMeta => ({
  supply: null,
  sight: 2,
  opensLand: false,
  stopsRivals: false,
  shelters: 0,
  ...overrides,
});

/** The default scenario's rules of combat. */
const NO_BONUSES: TierBonuses = {
  attack: 0,
  defence: 0,
  recovery: 0,
  movement: 0,
  sight: 0,
  overruns: 0,
  digsInAtOnce: false,
  noAttack: 0,
  suppressed: 0,
  losing: 0,
};
/** The tiers of the default scenario. */
export const TIERS: TierMeta[] = [
  { id: "green", name: "Green", from: 0, chevrons: 0, bonuses: NO_BONUSES },
  { id: "hardened", name: "Hardened", from: 30, chevrons: 1, bonuses: { ...NO_BONUSES, attack: 1, recovery: 1 } },
  {
    id: "veteran",
    name: "Veteran",
    from: 80,
    chevrons: 2,
    bonuses: {
      ...NO_BONUSES,
      attack: 2,
      defence: 1,
      recovery: 1,
      digsInAtOnce: true,
      noAttack: 1,
      suppressed: 1,
    },
  },
  {
    id: "elite",
    name: "Elite",
    from: 160,
    chevrons: 3,
    bonuses: {
      ...NO_BONUSES,
      attack: 3,
      defence: 1,
      recovery: 1,
      movement: 1,
      overruns: 30,
      digsInAtOnce: true,
      noAttack: 1,
      suppressed: 1,
    },
  },
];

export const COMBAT: CombatMeta = { zoneCompanies: 3, noAttack: 2, suppressed: 3, losing: 4, loses: 2 };

/** Outposts, for the worlds that have some: one that watches, one that carries supply on, and what goes with it. */
export const OUTPOST_TEMPLATES: ProjectionMeta["buildingTemplates"] = [
  {
    id: "post",
    type: "post",
    deposit: null,
    beside: null,
    lair: false,
    levels: [{ ...level({ credits: 100 }, 2, {}), outpost: does({ sight: 5 }) }],
  },
  {
    id: "node",
    type: "node",
    deposit: null,
    beside: null,
    lair: false,
    levels: [
      { ...level({ credits: 250, metals: 120 }, 3, {}, 1), outpost: does({ supply: 5 }) },
      { ...level({ credits: 400, metals: 200 }, 4, {}, 2), outpost: does({ supply: 8 }) },
    ],
  },
  {
    id: "silo",
    type: "oil_silo",
    deposit: null,
    beside: "node",
    lair: false,
    levels: [
      { ...level({ credits: 200 }, 3, {}), stores: { oil: 150 } },
      { ...level({ credits: 300 }, 3, {}), stores: { oil: 300 } },
    ],
  },
];

/** The lair of `BANDITS`, for the worlds that have some: nobody builds it. */
const CAMP_TEMPLATE: ProjectionMeta["buildingTemplates"][number] = {
  id: "bandit_camp",
  type: "bandit_camp",
  deposit: null,
  beside: null,
  lair: true,
  levels: [1, 2, 3].map((at) => ({ ...level({}, 0, {}), sprite: `bandit_camp_${at}`, outpost: does() })),
};

/** What is known of one of them, the first building of its world, while it is in sight. */
export const CAMP_IN_SIGHT: LairMeta = {
  building: 0,
  sends: 4,
  finds: [
    { type: "gain", resource: "credits", amount: 564, lost: 0 },
    { type: "gain", resource: "metals", amount: 150, lost: 50 },
  ],
  seen: { strength: 320, keeps: 400, risesIn: 18, guards: { infantry: 2 }, loot: { credits: 164 } },
};

/** A nation that is not the viewer's, of which next to nothing is known. */
const otherNation = (overrides: Pick<NationMeta, "id" | "name"> & Partial<NationMeta>): NationMeta => ({
  raiders: null,
  capital: null,
  fallen: null,
  resources: [],
  grid: null,
  districtOffers: [],
  outposts: null,
  payroll: null,
  roads: null,
  market: null,
  research: null,
  waiting: [],
  lasting: [],
  raids: [],
  truces: {},
  ...overrides,
});
export const BANDITS = otherNation({ id: 2, name: "Bandits", raiders: "bandits" });

/** What there is to research, for the worlds that have some: a second level and a division, each behind its own. */
export const TECHNOLOGIES: TechnologyMeta[] = [
  {
    id: "drilling",
    name: "Drilling",
    tier: 1,
    needs: [],
    cost: 10,
    unlocks: [{ type: "building", template: "mine", level: 2 }],
    effects: [],
  },
  { id: "census", name: "Census", tier: 1, needs: [], cost: 10, unlocks: [], effects: [] },
  {
    id: "drafts",
    name: "Drafts",
    tier: 2,
    needs: ["census", "drilling"],
    cost: 30,
    unlocks: [{ type: "unit", template: "infantry" }],
    effects: [],
  },
  {
    id: "beacons",
    name: "Beacons",
    tier: 3,
    needs: ["drafts"],
    cost: 60,
    unlocks: [{ type: "building", template: "node", level: 1 }],
    effects: [{ figure: "sight", of: null, percent: 0, units: 1 }],
  },
];

/** A nation that knows nothing and learns nothing yet, on 2.5 points a turn. */
export const researchOfNone = (overrides: Partial<ResearchMeta> = {}): ResearchMeta => ({
  points: 2.5,
  known: [],
  progress: {},
  queue: [],
  lost: 0,
  ...overrides,
});

/** A nation with no outpost yet, whose next one costs its template's price. */
export const NO_OUTPOSTS: OutpostsMeta = {
  surcharge: {},
  refusal: null,
  buildings: [],
  hosts: {},
  cutOff: [],
  buildingFigures: {},
};

/** A mine that extracts metals and draws electricity, and a plant that extracts nothing and makes some. */
const meta: ProjectionMeta = {
  version: 1,
  turn: 5,
  viewer: VIEWER,
  wholeMap: false,
  activeNation: VIEWER,
  nations: [],
  settlements: [],
  buildingTemplates: [
    {
      id: "mine",
      type: "mine",
      deposit: "metals",
      beside: null,
      lair: false,
      levels: [level({ credits: 200 }, 3, { metals: 5 }, 1), level({ credits: 300 }, 4, { metals: 8 }, 3)],
    },
    {
      id: "plant",
      type: "plant",
      deposit: null,
      beside: null,
      lair: false,
      levels: [level({ metals: 50 }, 2, { electricity: 3 })],
    },
  ],
  tiers: TIERS,
  unitTemplates: [
    {
      id: "infantry",
      type: "infantry_division",
      movement: 2,
      sight: 2,
      companies: 4,
      attack: 2,
      defence: 2,
      armored: false,
      climbs: false,
      upkeep: { credits: 1 },
      recruitment: { cost: { credits: 150, small_arms: 40 }, people: 1000, turns: 5 },
    },
    // those a nation starts with are all there are of it
    {
      id: "guard",
      type: "guard",
      movement: 2,
      sight: 2,
      companies: 4,
      attack: 0,
      defence: 1,
      armored: false,
      climbs: false,
      upkeep: { credits: 3 },
      recruitment: null,
    },
  ],
  lairs: [],
  technologies: [],
  alerts: [],
  alertsLog: [],
  combat: COMBAT,
  outcome: null,
};

/** A tile of a test's world, land in sight that nobody owns unless it says otherwise. */
export type TestTile = {
  terrain?: TerrainKind | typeof UNKNOWN_TERRAIN;
  owner?: number;
  /** `[resource, level]` of the deposit on it. */
  deposit?: [(typeof RESOURCES)[number], number];
  /** `[kind, level, state, turnsLeft, turnsTotal]` of the building on it. */
  building?: [number, number, number, number, number];
  district?: "laid out" | "under way";
  /** Whether a settlement of the owner's stands on it, numbered by its tile. */
  settlement?: boolean;
  /** Whether a unit of the owner's stands on it, able to move. */
  unit?: boolean;
  /** In supply of the viewer's. */
  supplied?: boolean;
  /** The turns the unit on it has gone without. */
  turnsUnsupplied?: number;
  /** What the unit on it has learned: nothing unless told otherwise. */
  experience?: number;
  /** `UnitState` bits of the unit on it. */
  unitState?: number;
  /** What the unit on it can still move, in points: 2 unless told otherwise. */
  movementLeft?: number;
  /** Whether the viewer sees it, as it does unless told otherwise. */
  visibility?: TileVisibility;
  /** The edges a road leaves it by, a bit each. */
  roads?: number;
};

const flagsOf = ({ deposit, district, supplied, settlement }: TestTile) =>
  (settlement ? TileFlags.Settlement : 0) |
  (supplied ? TileFlags.Supplied : 0) |
  (deposit ? TileFlags.Deposit : 0) |
  (district ? TileFlags.District : 0) |
  (district === "under way" ? TileFlags.DistrictWorks : 0);

/** A foothold, and the colony it can be raised to. */
export const FOOTHOLD: SettlementLevelMeta = {
  stage: SettlementStage.Foothold,
  people: 0,
  cost: {},
  turns: 1,
  housing: 1500,
  districts: { from: 1, to: 2, per: 500 },
  electricity: 1,
  recruitsAbove: null,
};
export const COLONY: SettlementLevelMeta = {
  stage: SettlementStage.Colony,
  people: 1000,
  cost: { credits: 300 },
  turns: 4,
  housing: 3000,
  districts: { from: 4, to: 6, per: 1500 },
  electricity: 3,
  recruitsAbove: 1000,
};

/** Nobody, unless told otherwise. */
export const peopleOf = (overrides: Partial<PeopleMeta> = {}): PeopleMeta => ({
  count: 0,
  change: 0,
  wants: [],
  starving: false,
  housing: { level: FOOTHOLD.housing, districts: 0, buildings: 0 },
  meals: {},
  changes: {},
  ...overrides,
});

/** What a foothold with nothing around it and nobody in it holds, unless told otherwise. */
export const holdingsOf = (overrides: Partial<SettlementHoldings> = {}): SettlementHoldings => ({
  level: FOOTHOLD,
  nextLevel: COLONY,
  turnsLeft: 0,
  turnsTotal: 0,
  raising: null,
  recruits: null,
  people: peopleOf(),
  districts: [],
  mostDistricts: 1,
  moreDistrictsAt: 500,
  own: { electricity: -1 },
  buildings: [],
  mayor: null,
  buildingFigures: {},
  ...overrides,
});

/** What a settlement's next district asks on the tiles given, next to it unless told otherwise. */
export const offerOf = (
  settlement: number,
  sites: number[],
  overrides: Partial<DistrictOffer> = {},
): DistrictOffer => ({
  settlement,
  sites,
  rings: 1,
  terms: { cost: { credits: 100 }, turns: 2 },
  refusal: null,
  housing: 500,
  ...overrides,
});

/** The default scenario's market with every price where it usually is, unless told otherwise, good by good. */
export const marketWith = (goods: Partial<Record<StoredResource, Partial<GoodMeta>>> = {}): MarketMeta => {
  const usual = { rate: 1000, past: [], room: 50_000 };
  const listed: GoodMeta[] = [
    { resource: "metals", lot: 10, buy: 52, sell: 28, ...usual },
    { resource: "oil", lot: 5, buy: 40, sell: 10, ...usual },
    { resource: "uranium", lot: 1, buy: 40, sell: 10, ...usual },
    { resource: "small_arms", lot: 100, buy: 25, sell: 3, ...usual },
    { resource: "vehicles", lot: 1, buy: 110, sell: 15, ...usual },
  ];
  return {
    step: 20,
    lowest: 200,
    highest: 3000,
    goods: listed.map((good) => ({ ...good, ...goods[good.resource] })),
  };
};

/** Enough of everything to pay for anything here, with none of it coming in. */
const PLENTY = RESOURCES.filter(isStored).map((resource) => ({
  resource,
  quantity: 10_000,
  income: 0,
  depletion: 0,
  limit: null,
}));

/** What the viewer is told of its own nation and settlements. */
export type TestViewer = {
  capital?: number | null;
  districtOffers?: DistrictOffer[];
  grid?: GridMeta;
  settlements?: SettlementMeta[];
  /** Given, the scenario has the outposts of `OUTPOST_TEMPLATES`. */
  outposts?: OutpostsMeta;
  payroll?: PayrollMeta;
  resources?: ProjectionMeta["nations"][number]["resources"];
  roads?: RoadsMeta;
  /** Given, the scenario has a market. */
  market?: MarketMeta;
  /** Given, the scenario has the technologies of `TECHNOLOGIES`. */
  research?: ResearchMeta;
  /** The events that wait for an answer, and what others left. */
  waiting?: WaitingEvent[];
  lasting?: LastingMeta[];
  /** The raids on it, and the lairs it knows of. */
  raids?: RaidMeta[];
  truces?: NationMeta["truces"];
  lairs?: LairMeta[];
  /** The other nations, which most tests do without: `BANDITS` among them for a world with raiders. */
  others?: NationMeta[];
  alerts?: AlertMeta[];
  alertsLog?: string[];
  /** Whether the whole map is shown, as the debug menu asks for. */
  wholeMap?: boolean;
};

/**
 * What the simulation sends of a world of the given tiles, `columns` to a row, every one of them in sight.
 * Units, buildings and deposits are numbered in the order of their tiles, and settlements by their tile's
 * index.
 */
export const snapshotOf = (
  columns: number,
  {
    capital = null,
    districtOffers = [],
    grid = NO_GRID,
    settlements = [],
    outposts,
    payroll = { paid: {}, unpaid: [], short: [] },
    resources = PLENTY,
    roads,
    market,
    research,
    waiting = [],
    lasting = [],
    raids = [],
    truces = {},
    lairs = [],
    others = [],
    alerts = [],
    alertsLog = [],
    wholeMap = false,
  }: TestViewer,
  tiles: readonly TestTile[],
): WorldSnapshotData => {
  const posted = tiles.flatMap((tile, index) => (tile.unit ? [{ index, owner: tile.owner ?? NOBODY }] : []));
  const settled = tiles.flatMap((tile, index) => (tile.settlement ? [{ index, owner: tile.owner ?? NOBODY }] : []));
  const built = tiles.flatMap((tile, index) => (tile.building ? [{ index, row: tile.building }] : []));
  const mined = tiles.flatMap((tile, index) => (tile.deposit ? [{ index, row: tile.deposit }] : []));
  return {
    meta: {
      ...meta,
      nations: [
        {
          id: VIEWER,
          name: "Viewer",
          raiders: null,
          capital,
          fallen: null,
          resources,
          districtOffers,
          grid,
          outposts: outposts ?? NO_OUTPOSTS,
          payroll,
          roads: roads ?? null,
          market: market ?? null,
          research: research ?? null,
          waiting,
          lasting,
          raids,
          truces,
        },
        ...others,
      ],
      settlements,
      lairs,
      buildingTemplates: [
        ...meta.buildingTemplates,
        ...(outposts || others.some(({ raiders }) => raiders !== null) ? OUTPOST_TEMPLATES : []),
        ...(others.some(({ raiders }) => raiders !== null) ? [CAMP_TEMPLATE] : []),
      ],
      technologies: research ? TECHNOLOGIES : [],
      alerts,
      alertsLog,
      wholeMap,
    },
    columns,
    rows: tiles.length / columns,
    terrain: new Uint8Array(tiles.map(({ terrain = TerrainKind.Flat }) => terrain)),
    vegetation: new Uint8Array(tiles.length).fill(Vegetation.None),
    elevations: new Int16Array(tiles.length),
    visibility: new Uint8Array(tiles.map(({ visibility = TileVisibility.Visible }) => visibility)),
    tileOwner: new Uint16Array(tiles.map(({ owner = NOBODY }) => owner)),
    tileSphere: new Uint16Array(tiles.length).fill(NOBODY),
    tileFlags: new Uint8Array(tiles.map(flagsOf)),
    tileRoads: new Uint8Array(tiles.map(({ roads = 0 }) => roads)),
    units: {
      ids: new Uint32Array(posted.map((_, id) => id)),
      tiles: new Uint32Array(posted.map(({ index }) => index)),
      owners: new Uint16Array(posted.map(({ owner }) => owner)),
      companies: new Uint8Array(posted.length).fill(4),
      suppressed: new Uint8Array(posted.length),
      lost: new Uint8Array(posted.length),
      kinds: new Uint8Array(posted.length),
      movementLeft: new Uint8Array(posted.map(({ index }) => (tiles[index].movementLeft ?? 2) * HALF_POINTS)),
      turnsUnsupplied: new Uint8Array(posted.map(({ index }) => tiles[index].turnsUnsupplied ?? 0)),
      tiers: new Uint8Array(
        posted.map(({ index }) => TIERS.findLastIndex(({ from }) => from <= (tiles[index].experience ?? 0))),
      ),
      // a rival's is its own to know
      experience: new Uint32Array(
        posted.map(({ index, owner }) => (owner === VIEWER ? (tiles[index].experience ?? 0) : 0)),
      ),
      states: new Uint8Array(posted.map(({ index }) => tiles[index].unitState ?? 0)),
    },
    settlements: {
      ids: new Uint32Array(settled.map(({ index }) => index)),
      tiles: new Uint32Array(settled.map(({ index }) => index)),
      owners: new Uint16Array(settled.map(({ owner }) => owner)),
      stages: new Uint8Array(settled.length),
    },
    buildings: {
      ids: new Uint32Array(built.map((_, id) => id)),
      tiles: new Uint32Array(built.map(({ index }) => index)),
      owners: new Uint16Array(built.map(({ index }) => tiles[index].owner ?? NOBODY)),
      kinds: new Uint8Array(built.map(({ row: [kind] }) => kind)),
      levels: new Uint8Array(built.map(({ row: [, buildingLevel] }) => buildingLevel)),
      states: new Uint8Array(built.map(({ row: [, , state] }) => state)),
      turnsLeft: new Uint16Array(built.map(({ row: [, , , turnsLeft] }) => turnsLeft)),
      turnsTotal: new Uint16Array(built.map(({ row: [, , , , turnsTotal] }) => turnsTotal)),
    },
    deposits: {
      ids: new Uint32Array(mined.map((_, id) => id)),
      tiles: new Uint32Array(mined.map(({ index }) => index)),
      resources: new Uint8Array(mined.map(({ row: [resource] }) => RESOURCES.indexOf(resource))),
      levels: new Uint8Array(mined.map(({ row: [, depositLevel] }) => depositLevel)),
      quantities: new Uint32Array(mined.map(({ row: [, depositLevel] }) => depositLevel * 100)),
      recharges: new Uint32Array(mined.length),
      turnsLeft: new Uint16Array(mined.length).fill(0xffff),
    },
  };
};

/** The same world, as the client holds it. */
export const worldOf = (...world: Parameters<typeof snapshotOf>): WorldState =>
  applyProjection(null, { kind: "full", snapshot: snapshotOf(...world) }).state;
