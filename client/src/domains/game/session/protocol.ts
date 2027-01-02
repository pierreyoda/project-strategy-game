/**
 * The wire format between the client and the `wasm_bridge` crate, mirrored by hand.
 *
 * Mirrored rather than generated, like `TerrainKind` mirrors the `procgen` enum: each type below
 * names its Rust counterpart, and the two move together.
 *
 * Commands and events are JSON because they are low-frequency and shape-heavy. The map is not: it
 * travels as typed arrays, see `projection.ts` in `core`.
 */

import type { Resource, StoredResource } from "../resources";

/** Offset coordinates, like `OffsetCoordsWire` in the `wasm_bridge` crate. */
export type OffsetCoordsWire = {
  col: number;
  row: number;
};

/**
 * The kinds of map there are to generate, like `MapLayoutWire` in the `wasm_bridge` crate: a few continents
 * for any number of nations, or a duel - one large continent, a nation towards either end of it and small
 * islands around - for two and no other number.
 */
export type MapLayout = "planet" | "duel";

/** How a new game starts, like `NewGameSettings` in the `wasm_bridge` crate. */
export type NewGameSettings = {
  seed: number;
  columns: number;
  rows: number;
  /** How many nations play, the local player included. Defaults to 2 in the bridge. */
  nations?: number;
  /** Share of the map covered by the seas, from 0 to 1. Defaults to 0.575 in the bridge. */
  oceanCoverage?: number;
  /** What kind of map it is played on. Defaults to a planet in the bridge. */
  layout?: MapLayout;
  /**
   * The scripts the game runs: one scenario, which a game cannot start without, at most one AI script,
   * and any number of alerts scripts. For now the AI script plays every nation but the local player's -
   * the stub does without one - and nothing yet hands part of the player's nation to a script.
   */
  scripts: readonly ScriptSource[];
};

/**
 * A script sent with a new game, like `ScriptSourceWire` in the `wasm_bridge` crate: a single file, which has nothing
 * of another it does not import.
 */
export type ScriptSource = {
  /**
   * What the script is called in errors and in the turn log, and what a `module` is imported as: where its file is in
   * `scripts/`, "common/map" for `scripts/common/map.rhai`.
   */
  name: string;
  /**
   * Like `ScriptKind` in the `scripting` crate: decides the hooks the script must declare. A `module` has none:
   * it is there for the others to import.
   */
  kind: "ai" | "raiders" | "scenario" | "alerts" | "module";
  source: string;
};

/** An order, like `GameCommand` in the `core` crate. */
export type GameCommand =
  | { type: "moveUnit"; unit: number; path: readonly OffsetCoordsWire[] }
  /** Another nation's unit next to it, once a turn: settled at once. */
  | { type: "attackUnit"; unit: number; target: number }
  /** Where the unit stands, which is spent. Without a name, it is named out of its nation's culture. */
  | { type: "foundSettlement"; founder: number; name: string | null }
  /** On a tile of the nation's own land; the building belongs to its nearest settlement. */
  | { type: "constructBuilding"; template: string; tile: OffsetCoordsWire }
  /** On a free land tile in sight and in supply, whoever's but a rival's. */
  | { type: "buildOutpost"; template: string; tile: OffsetCoordsWire }
  /** The building's next level, one at a time. */
  | { type: "upgradeBuilding"; building: number }
  /** At once and for free, with nothing back: the district under it stays. */
  | { type: "demolishBuilding"; building: number }
  /** On a free land tile of the nation's own, next to the settlement. */
  | { type: "layOutDistrict"; settlement: number; tile: OffsetCoordsWire }
  /** All along a path of adjacent tiles, the one it starts from included: `RoadPlan.path`, as coordinates. */
  | { type: "layRoad"; path: readonly OffsetCoordsWire[] }
  /** The settlement's next level, once it has the people for it. */
  | { type: "upgradeSettlement"; settlement: number }
  /** Out of the settlement's people, who leave it at once; one at a time. */
  | { type: "raiseUnit"; settlement: number; template: string }
  /** At once and for nothing back. */
  | { type: "disbandUnit"; unit: number }
  /** One of those it lost, once a turn: suppressed at first, for its share of what the unit was raised for. */
  | { type: "replaceCompany"; unit: number }
  /** On or off, at once and for free: all of them or, if one cannot be, none. */
  | { type: "switchBuildings"; buildings: readonly number[]; on: boolean }
  /** At once: so many lots of each good, bought above zero and sold below. All of it or, if it cannot be, none. */
  | { type: "trade"; lots: Deal }
  /** These technologies, one after the other, and nothing else: each after those it needs. */
  | { type: "research"; queue: readonly string[] }
  /** Answer an event that waits, by its number, with one of its options. */
  | { type: "answerEvent"; event: number; option: string };

/** So many lots of each good, bought above zero and sold below, like `Lots` in the `core` crate. */
export type Deal = Partial<Record<StoredResource, number>>;

/** Why an order was refused, like `CommandRejection` in the `core` crate. */
export type CommandRejection = {
  kind:
    /** One nation is left: there is nothing more to order. */
    | "gameOver"
    | "fallen"
    | "notForRaiders"
    | "notYourTurn"
    | "unknownEntity"
    | "unknownDefinition"
    | "notYours"
    | "outOfCharge"
    | "illegalMove"
    | "tileOccupied"
    | "nameRefused"
    | "insufficientResources"
    | "illegalPlacement"
    | "missingDeposit"
    | "noSettlement"
    | "atMaxLevel"
    | "worksUnderWay"
    | "tooFewPeople"
    | "noDistrict"
    | "districtRefused"
    | "outpostRefused"
    | "unitRefused"
    | "attackRefused"
    | "replacementRefused"
    | "tradeRefused"
    | "researchRefused"
    | "answerRefused"
    | "raidRefused"
    /** A technology has to be known first. */
    | "locked"
    | "dependedOn"
    | "notImplemented";
  message: string;
};

/** Why a turn did not begin, like `TurnRefusal` in the `core` crate. */
export type TurnRefusal =
  | {
      kind: "gridShort";
      /** The buildings that would go without electricity: switched off, the turn can end. */
      buildings: number[];
      message: string;
    }
  /** The numbers of the events to answer: then the turn can end. */
  | { kind: "eventsWaiting"; events: number[]; message: string }
  /** There is no next turn. */
  | { kind: "gameOver"; message: string };

/** How a game ended, like `OutcomeWire` in the `wasm_bridge` crate. */
export type Outcome = {
  /** The only nation still standing. */
  winner: number;
  /** The one the last of the others fell on. */
  turn: number;
};

/** What an attack did to one side of it, like `SideWire` in the `wasm_bridge` crate. */
export type FightSide = {
  unit: number;
  nation: number;
  /** Where it stood. */
  tile: number;
  /** The companies the fight cost it. */
  lost: number;
  suppressed: number;
  destroyed: boolean;
};

/** An attack that was made and what came of it, like `Fight` in the `core` crate. */
export type Fight = {
  /** Before chance had its say. */
  odds: number;
  attacker: FightSide;
  defender: FightSide;
  /** Where the defender fell back to, `null` when it did not. */
  fellBack: number | null;
  /** Whether it had to with nowhere to go: all it has is suppressed instead. */
  cornered: boolean;
  /** Whether the attacker can attack again this turn. */
  again: boolean;
};

/** Something that happened during a turn, like `GameEvent` in the `core` crate. */
export type GameEvent =
  | { type: "turnStarted"; turn: number }
  | { type: "log"; nation: number | null; message: string }
  | { type: "unitMoved"; unit: number; from: number; to: number }
  | ({ type: "unitAttacked" } & Fight)
  /** Out of supply for too long, next to an enemy: so many companies were lost to it. */
  | { type: "unitStarved"; nation: number; unit: number; tile: number; lost: number }
  /** A unit lost its last company: it is gone. `tile` is where it stood. */
  | { type: "unitDestroyed"; unit: number; nation: number; tile: number }
  /** A nation raises and pays its units out of sight of the others: these are its own to know. */
  | { type: "raisingStarted"; nation: number; settlement: number }
  | { type: "unitRaised"; nation: number; unit: number; settlement: number }
  | { type: "companyReplaced"; nation: number; unit: number; settlement: number }
  /** One of the viewer's own is in another tier of `ProjectionMeta.tiers`, by its ID: it `rose` to it, or fell back to it. */
  | { type: "tierReached"; nation: number; unit: number; tile: number; tier: string; rose: boolean }
  /** Its upkeep could not be paid; told the turn it begins, once. */
  | { type: "unitUnpaid"; nation: number; unit: number }
  | { type: "unitDisbanded"; nation: number; unit: number }
  | { type: "settlementFounded"; settlement: number; nation: number; tile: number }
  /*
   * The building events name the nation they are about: how its buildings fare is its own to know,
   * like `BuildingHalted` and the rest of them in the `core` crate.
   */
  /** `settlement` is null for an outpost and what stands beside one, which belong to none. */
  | { type: "constructionStarted"; nation: number; building: number; settlement: number | null }
  | { type: "upgradeStarted"; nation: number; building: number; level: number }
  /** Its works completed: it works at `level` from the next turn on. */
  | { type: "buildingCompleted"; nation: number; building: number; level: number }
  /** It stopped for want of its maintenance or of electricity; told the turn it stops, once. */
  | { type: "buildingHalted"; nation: number; building: number; cause: "unpaid" | "unpowered" }
  | { type: "outpostCutOff"; nation: number; building: number }
  | { type: "outpostResupplied"; nation: number; building: number }
  /** `nation` took it from `from`, with all that goes with it. `left` of its people are gone. */
  | { type: "settlementTaken"; nation: number; from: number; settlement: number; tile: number; left: number }
  | { type: "outpostTaken"; nation: number; from: number; building: number; tile: number }
  /** The raiders' lair, `from`, is close to the nation: from which side of its capital, `null` without one. */
  | { type: "lairFounded"; nation: number; from: number; building: number; side: Bearing | null }
  /** Raiders, `from`, gather to raid something of the nation's: the raid sets out in `turns`. */
  | { type: "raidGathering"; nation: number; from: number; target: number; side: Bearing; turns: number }
  /** A raid is over, with nothing sacked: its raiders were `beaten` to the last, or went back. */
  | { type: "raidOver"; nation: number; from: number; beaten: boolean }
  /** Raiders sacked a settlement, which its nation keeps. `razed` are the templates of the buildings gone. */
  | {
      type: "settlementSacked";
      nation: number;
      from: number;
      settlement: number;
      tile: number;
      stolen: ResourceAmounts;
      left: number;
      razed: string[];
    }
  /** Raiders razed an outpost, with all that went with it. */
  | { type: "outpostRazed"; nation: number; from: number; building: number; tile: number }
  /** The nation destroyed a lair of raiders', `from`: `came` is what was there. */
  | {
      type: "lairCleared";
      nation: number;
      from: number;
      building: number;
      tile: number;
      level: number;
      came: Consequence[];
    }
  /** A nation lost its last settlement, to `by`: it is out of the game. */
  | { type: "nationFell"; nation: number; by: number }
  /** Every other nation fell: the game is over. */
  | { type: "gameWon"; nation: number }
  | { type: "buildingDemolished"; nation: number; building: number }
  /** The works to raise it to `stage` were ordered. */
  | { type: "settlementUpgradeStarted"; nation: number; settlement: number; stage: SettlementStage }
  /** Its works completed: it is at `stage` from now on. */
  | { type: "settlementUpgraded"; nation: number; settlement: number; stage: SettlementStage }
  /** It went without electricity: its works and its districts' wait. Told the turn it goes dark, once. */
  | { type: "settlementDark"; nation: number; settlement: number }
  /** Its people went unfed: some leave every turn until there is enough for the rest. Told as it begins, once. */
  | { type: "famineStarted"; nation: number; settlement: number }
  /** Never a rival's: what it learns is its own to know. */
  | { type: "technologyDiscovered"; nation: number; technology: string }
  /** A scripted event happened to the viewer, and waits for an answer: a rival's are not told. */
  | { type: "incidentRaised"; nation: number; number: number; title: string }
  /** The viewer answered one: the words of the option, and what came of it, of each chance what was drawn. */
  | {
      type: "incidentAnswered";
      nation: number;
      number: number;
      title: string;
      option: string;
      came: Consequence[];
    }
  /** A deposit the nation drew on ran dry. */
  | { type: "depositExhausted"; nation: number; deposit: number }
  | { type: "resourceShortage"; nation: number; resource: Resource }
  | { type: "commandRejected"; nation: number; reason: string }
  /** What a controller said while planning for a nation, like `ControllerLog`: not narrative. */
  | { type: "controllerLog"; nation: number; controller: string; message: string };

/** A phase of turn resolution, like `TurnPhase::name` in the `core` crate. */
export type TurnPhase =
  | "player_commit"
  | "ai_planning"
  | "economy"
  | "logistics"
  | "military"
  | "population"
  | "events"
  | "fog"
  | "finalize"
  | "idle"
  | "done";

export const TURN_PHASE_NAMES: Record<TurnPhase, string> = {
  player_commit: "Committing orders",
  ai_planning: "Other nations are planning",
  economy: "Economy",
  logistics: "Logistics",
  military: "Military",
  population: "Population",
  events: "Events",
  fog: "Reconnaissance",
  finalize: "Wrapping up the turn",
  idle: "Idle",
  done: "Done",
};

/** What a nation knows of a tile, like `TileVisibility` in the `core` crate. */
export const TileVisibility = {
  Unexplored: 0,
  Fogged: 1,
  Visible: 2,
} as const;
export type TileVisibility = (typeof TileVisibility)[keyof typeof TileVisibility];

/** Bits of the per-tile flags buffer, like `projection::tile_flags` in the `core` crate. */
export const TileFlags = {
  Settlement: 1 << 0,
  Building: 1 << 1,
  /** In supply of the viewer's own nation. */
  Supplied: 1 << 2,
  Infrastructure: 1 << 3,
  Deposit: 1 << 4,
  /** A district is laid out on it, or is being: see `DistrictWorks`. */
  District: 1 << 5,
  /** Its district is still being laid out: nothing can be built on it yet. */
  DistrictWorks: 1 << 6,
} as const;

/** How far a settlement was raised, like `SettlementStage` in the `core` crate. */
export const SettlementStage = {
  Foothold: 0,
  Colony: 1,
  Town: 2,
  City: 3,
} as const;
export type SettlementStage = (typeof SettlementStage)[keyof typeof SettlementStage];

/** The "no nation" value of the owner buffers, like `projection::NO_NATION` in the `core` crate. */
export const NO_NATION = 0xffff;

/**
 * A nation's stockpile of one resource, like `ResourceWire` in the `wasm_bridge` crate: what it holds, and what the next
 * turn does to it - its buildings' production and maintenance included, forecast by core.
 */
export type ResourceMeta = {
  resource: StoredResource;
  quantity: number;
  /** Gained next turn. */
  income: number;
  /** Lost next turn. */
  depletion: number;
  /** The most of it the nation has room for, `null` without a limit. */
  limit: number | null;
};

/** A nation, like `NationWire` in the `wasm_bridge` crate. */
export type NationMeta = {
  id: number;
  name: string;
  /** The side of raiders it is, by its name in the scenario: `null` for a nation that plays to win. */
  raiders: string | null;
  /** The settlement it rules from, by its ID: `null` until the viewer knows of it. */
  capital: number | null;
  /** How it fell, which everyone is told: `null` while it stands. */
  fallen: FallMeta | null;
  /** Only ever filled for the viewer: what a rival holds is not public knowledge. */
  resources: ResourceMeta[];
  /** Its electricity. Only ever there for the viewer, likewise. */
  grid: GridMeta | null;
  /** What each of its settlements' next district asks. Only ever filled for the viewer, likewise. */
  districtOffers: DistrictOffer[];
  /** Its outposts, and what one more asks. Only ever there for the viewer, likewise. */
  outposts: OutpostsMeta | null;
  /** What its divisions take, and those that go without. Only ever there for the viewer, likewise. */
  payroll: PayrollMeta | null;
  /**
   * What laying roads asks, and those it is laying: `null` in a scenario without any to lay. Only ever there
   * for the viewer, likewise.
   */
  roads: RoadsMeta | null;
  /** The market as it has it: `null` in a scenario without one. Only ever there for the viewer, likewise. */
  market: MarketMeta | null;
  /** What it knows and learns: `null` in a scenario without research. Only ever there for the viewer, likewise. */
  research: ResearchMeta | null;
  /** The events that wait for its answer, the oldest first. Only ever filled for the viewer, likewise. */
  waiting: WaitingEvent[];
  /** What events left to move its figures for a while. Only ever filled for the viewer, likewise. */
  lasting: LastingMeta[];
  /** The raids it was told of, until they are over. Only ever filled for the viewer, likewise. */
  raids: RaidMeta[];
  /** The raiders that leave it alone, by their ID, each for so many turns still, this one included. Likewise. */
  truces: Record<number, number>;
};

/** Where something is, seen from somewhere else, like `Bearing` in the `core` crate. */
export type Bearing = "north" | "north-east" | "east" | "south-east" | "south" | "south-west" | "west" | "north-west";

/** A raid on the viewer, like `RaidWire` in the `wasm_bridge` crate. */
export type RaidMeta = {
  /** The raiders it is of. */
  from: number;
  /** The tile of the settlement or the outpost it is after, and where it comes from, seen from there. */
  target: number;
  side: Bearing;
  /** How many turns it sets out in: none once it has. */
  setsOutIn: number;
  /** The tile of its lair, `null` unless the viewer knows of one there. */
  lair: number | null;
  /** How many raiders it counts, `null` unless they gather in sight. */
  count: number | null;
};

/** A lair of raiders' the viewer knows of, like `LairWire` in the `wasm_bridge` crate. */
export type LairMeta = {
  /** One of `BuildingsBuffers.ids`. */
  building: number;
  /** How many raiders it sends at once, at most. */
  sends: number;
  /** What destroying it gives the viewer, what its raiders stole included when it is in sight. */
  finds: Consequence[];
  /** What goes on there: `null` while it is out of sight. */
  seen: {
    strength: number;
    /** The most strength it keeps. */
    keeps: number;
    /** The turns before it rises a level: `null` for one that stays at its own. */
    risesIn: number | null;
    /** The raiders that stay around it, by their templates' IDs. */
    guards: Partial<Record<string, number>>;
    /** What its raiders stole. */
    loot: ResourceAmounts;
  } | null;
};

/** An event that waits for an answer, like `WaitingWire` in the `wasm_bridge` crate. */
export type WaitingEvent = {
  /** What its answer goes by. */
  number: number;
  /** An icon, by the name its script gives it. */
  icon: string;
  /** What it is about: one of them at most, and neither for the nation as a whole. */
  settlement: number | null;
  unit: number | null;
  title: string;
  text: string;
  options: EventOption[];
};

/** What can be made of an event, like `OptionWire` in the `wasm_bridge` crate. */
export type EventOption = {
  id: string;
  text: string;
  cost: ResourceAmounts;
  /** Why it cannot be chosen, whatever its cost; `null` when it can. */
  closed: string | null;
  /** What it comes to as things stand: what choosing it does. */
  does: Consequence[];
};

/** Something an event does, like `ConsequenceWire` in the `wasm_bridge` crate. */
export type Consequence =
  /** `lost` is what there is no room for. */
  | { type: "gain"; resource: StoredResource; amount: number; lost: number }
  | { type: "lose"; resource: StoredResource; amount: number }
  | { type: "people"; settlement: number; change: number }
  /** What moves figures for a while, this turn's included: a settlement's, or all its nation has for `null`. */
  | { type: "lasting"; settlement: number | null; turns: number; effects: EffectMeta[] }
  /** A division comes out next to a settlement, by its template's ID. */
  | { type: "unit"; template: string; settlement: number }
  | { type: "companies"; unit: number; change: number }
  | { type: "replaceMayor"; settlement: number }
  /** `lost` is what the nation has nothing to put into. */
  | { type: "research"; points: number; lost: number }
  /** Raiders, by the name they go by, leave the nation alone, and one of their lairs gets so much stronger. */
  | { type: "truce"; raiders: string; turns: number; strength: number }
  /** One or the other, the first so many times out of 100. */
  | { type: "chance"; percent: number; then: Consequence[]; otherwise: Consequence[] }
  /** There is something nobody knows. */
  | { type: "unknown" }
  | { type: "nothing" }
  /** Another event, so many turns later. */
  | { type: "follow"; turns: number };

/** What an event left to move figures for a while, like `LastingWire` in the `wasm_bridge` crate. */
export type LastingMeta = {
  /** The event it comes of. */
  title: string;
  /** `null` for all its nation has. */
  settlement: number | null;
  /** How many turns it still counts for, this one included. */
  turns: number;
  effects: EffectMeta[];
};

/** What a nation knows and learns, like `ResearchWire` in the `wasm_bridge` crate. Technologies go by their IDs. */
export type ResearchMeta = {
  /** The points its next turn gives, to the hundredth. */
  points: number;
  known: string[];
  /** The points it already put into those it does not know. */
  progress: Record<string, number>;
  /** Those it researches, one after the other. */
  queue: string[];
  /** The points of its last turn that went to nothing. */
  lost: number;
};

/** Something to research, like `TechnologyWire` in the `wasm_bridge` crate. */
export type TechnologyMeta = {
  id: string;
  name: string;
  /** How far down the tree it is, from 1: after everything it needs. */
  tier: number;
  /** By their IDs. */
  needs: string[];
  /** In points. */
  cost: number;
  unlocks: Unlock[];
  effects: EffectMeta[];
};

/** What a technology lets a nation have, by the ID of its template: a level of a building, or a division. */
export type Unlock = { type: "building"; template: string; level: number } | { type: "unit"; template: string };

/** How a nation fell, like `FallWire` in the `wasm_bridge` crate: `seat` was its last settlement, and `by` took it. */
export type FallMeta = { turn: number; seat: string; by: number };

/**
 * The market as a nation has it, like `MarketWire` in the `wasm_bridge` crate. Rates, and how far they go, are in
 * thousandths of a usual price.
 */
export type MarketMeta = {
  /** How far a lot moves the price of its good: up when it is bought, down when it is sold. */
  step: number;
  lowest: number;
  highest: number;
  goods: GoodMeta[];
};

export type GoodMeta = {
  resource: StoredResource;
  /** How much of it changes hands at once, and what that usually costs and brings in. */
  lot: number;
  buy: number;
  sell: number;
  /** Where its price is now, and where each of the last turns left it, the oldest first. */
  rate: number;
  past: number[];
  /** How much more of it the nation can take in. */
  room: number;
};

/** What a nation's units take of its next turn, like `PayrollWire` in the `wasm_bridge` crate. */
export type PayrollMeta = {
  paid: ResourceAmounts;
  /** The units that went unpaid the last turn. */
  unpaid: number[];
  /** Those there will be nothing left for the next one. */
  short: number[];
};

/** The roads a nation can lay, by the scenario's rules, like `RoadsWire` in the `wasm_bridge` crate. */
export type RoadsMeta = {
  /** What a tile costs on open plains. */
  cost: ResourceAmounts;
  /** How many times that it costs on hills, on ice or in a forest. */
  rough: number;
  tilesPerTurn: number;
  /** In the order they were asked for. */
  works: RoadWorksMeta[];
};

/** A road being laid, by row-major tile index, like `RoadWorksWire` in the `wasm_bridge` crate. */
export type RoadWorksMeta = {
  /** What is left to lay, from the tile the road has reached. */
  path: number[];
  /** The tile being worked on. */
  front: number;
  turnsLeft: number;
  turnsTotal: number;
};

/** What a tile is to a road, like `road_ground_code` in the `wasm_bridge` crate. */
export const RoadGround = {
  Open: 0,
  /** A road can start from it: a settlement, a building or an outpost of the viewer's, or a road. */
  Start: 1,
  Mountains: 2,
  Water: 3,
  RivalLand: 4,
  Unexplored: 5,
} as const;
export type RoadGround = (typeof RoadGround)[keyof typeof RoadGround];

/** The best road through the tiles asked for, or why there is none, like `RoadRouteWire` in the `wasm_bridge` crate. */
export type RoadRoute =
  | ({ kind: "plan" } & RoadPlan)
  | {
      kind: "refused";
      reason: string;
      /** The tile it is about, if it is about one. */
      tile: number | null;
    };

export type RoadPlan = {
  /** From where it starts to where it ends, by row-major tile index. */
  path: number[];
  /** How many tiles of it have no road yet, which are those paid for. */
  tiles: number;
  cost: ResourceAmounts;
  turns: number;
  /** What going all along it takes, before and after, counted in `HALF_POINTS`. */
  walkBefore: number;
  walkAfter: number;
};

/** What a nation has out of its settlements, like `OutpostsWire` in the `wasm_bridge` crate. */
export type OutpostsMeta = {
  /**
   * What the next one costs on top of its template's price, by the scenario's rules, or the reason it cannot
   * have one more - always one of the two.
   */
  surcharge: ResourceAmounts | null;
  refusal: string | null;
  /** Those still being built included, and what stands beside them. */
  buildings: BuildingShare[];
  /** The outpost each building beside one works with, by the building's ID. */
  hosts: Record<number, number>;
  /** Those out of supply, and the buildings beside them or on land they opened that stop with them. */
  cutOff: number[];
  /**
   * What each level of the outposts, and of what stands beside them, comes to for the nation: like
   * `SettlementHoldings.buildingFigures`, which has the others.
   */
  buildingFigures: Record<string, BuildingFigures[]>;
};

/** A building's part in its nation's next turn, like `BuildingShareWire` in the `wasm_bridge` crate. */
export type BuildingShare = { id: number; changes: ResourceChanges };

/**
 * What a nation's electricity comes to next turn, like `GridWire` in the `wasm_bridge` crate: forecast by
 * core, which settles plants first, then settlements, then the other buildings, the first built first.
 */
export type GridMeta = {
  supply: number;
  /** What its settlements and its buildings ask for, served or not. */
  demand: number;
  /** How much of `demand` is its settlements'. */
  settlements: number;
  /** How much the balance changes by once the works under way complete. */
  coming: number;
  /** The buildings going without. The turn does not end while there are any: switched off, it does. */
  short: number[];
  /** The settlements going without, which have no switch: the works there wait, and nobody comes to live there. */
  dark: number[];
};

/**
 * A settlement's next district, like `DistrictOfferWire` in the `wasm_bridge` crate: its terms, by the
 * scenario's rules, or the reason it cannot have one - always one of the two.
 */
export type DistrictOffer = {
  settlement: number;
  /** The tiles it could go on, by row-major index, whatever its terms. */
  sites: number[];
  /** How many rings around the settlement it goes on: 2 once the first has no room left. */
  rings: number;
  terms: { cost: ResourceAmounts; turns: number } | null;
  refusal: string | null;
  /** The people the district would house. */
  housing: number;
};

/**
 * What a building or a settlement changes of each resource next turn: made less taken, zeros left out. Whole units, but
 * for research, which goes to the hundredth.
 */
export type ResourceChanges = Partial<Record<Resource, number>>;

/** A settlement the viewer knows of, like `SettlementWire` in the `wasm_bridge` crate. */
export type SettlementMeta = {
  id: number;
  name: string;
  /** What belongs to it. Only ever there for the viewer's own: what a rival's makes is not public knowledge. */
  holdings: SettlementHoldings | null;
};

/**
 * What belongs to a settlement, and what each part of it changes of the next turn, as core forecasts it:
 * nothing for a building that is off or halts, but for the electricity one going without still asks for.
 */
export type SettlementHoldings = {
  /** The level it was raised to. */
  level: SettlementLevelMeta;
  /** What it can be raised to next, whether or not it can be yet: `null` at the last level. */
  nextLevel: SettlementLevelMeta | null;
  /** Turns the works raising it have left, and take in all: zero without any. */
  turnsLeft: number;
  turnsTotal: number;
  /** The unit it is raising, `null` when it raises none. */
  raising: RaisingMeta | null;
  /** The people it can raise units out of, `null` at a level that raises none. */
  recruits: number | null;
  people: PeopleMeta;
  /** Its districts by row-major tile index, those being laid out included: their turns are zero once done. */
  districts: { tile: number; turnsLeft: number; turnsTotal: number }[];
  /** The most districts it can have, with its level and its people. */
  mostDistricts: number;
  /** The people it takes for one more: `null` when that takes its next level. */
  moreDistrictsAt: number | null;
  /** What it takes itself, its people and its buildings aside. */
  own: ResourceChanges;
  /** Its buildings, those still being built included. */
  buildings: BuildingShare[];
  /** Who runs it: `null` in a scenario without any mayors. */
  mayor: LeaderMeta | null;
  /**
   * What each level of each building template comes to in it, by the template's `id`, level n at `[n - 1]`: what
   * `ProjectionMeta.buildingTemplates` says before anything moves it. Read through `state/figures.ts`.
   */
  buildingFigures: Record<string, BuildingFigures[]>;
};

/** A unit a settlement is raising, like `RaisingWire` in the `wasm_bridge` crate. */
export type RaisingMeta = {
  /** Its index in `ProjectionMeta.unitTemplates`. */
  kind: number;
  turnsLeft: number;
  turnsTotal: number;
};

/** Who leads something - a settlement, for now - like `LeaderWire` in the `wasm_bridge` crate. */
export type LeaderMeta = {
  /** What their portrait goes by, with their gender: nobody else in the game ever has the same. */
  number: number;
  name: string;
  gender: Gender;
  traits: TraitMeta[];
};

/** Like `people::leaders::Gender` in the `core` crate. */
export type Gender = "woman" | "man";

/** What a leader is good at or like, as the scenario defines it. */
export type TraitMeta = {
  id: string;
  name: string;
  /** What it is about. */
  kind: TraitKind;
  effects: EffectMeta[];
};

/** Like `people::traits::TraitKind` in the `core` crate. */
export type TraitKind = "physical" | "personality" | "lifestyle" | "ability" | "custom";

/**
 * How something moves a figure of a settlement, like `EffectWire` in the `wasm_bridge` crate: by a share of
 * itself, then by so many units. A trait's and a technology's; whatever else moves figures will say it the same way.
 */
export type EffectMeta = {
  figure: EffectFigure;
  /** Which one, of a figure there are several of: a resource, or what works are for. */
  of: Resource | WorksOf | null;
  percent: number;
  units: number;
};

/** What works are for, like `effects::Project` in the `core` crate. */
export type WorksOf = "buildings" | "districts" | "levels";

/** The figures of a settlement something can move, like `effects::Stat` in the `core` crate. */
export type EffectFigure =
  | "production"
  | "maintenance"
  | "cost"
  | "turns"
  | "taxes"
  | "meals"
  | "growth"
  | "leaving"
  | "housing"
  | "electricity"
  | "supply"
  | "sight";

/**
 * The most districts a level takes, like `DistrictCapWire` in the `wasm_bridge` crate: `from`, and one more for
 * every `per` people beyond those the level takes, up to `to`.
 */
export type DistrictCap = { from: number; to: number; per: number };

/** A level of a settlement's, like `SettlementLevelWire` in the `wasm_bridge` crate: the scenario's figures. */
export type SettlementLevelMeta = {
  stage: SettlementStage;
  /** What being raised to it takes. */
  people: number;
  cost: ResourceAmounts;
  turns: number;
  /** The people the settlement houses itself, its districts and buildings aside. */
  housing: number;
  /** The most districts it can have, by its people. */
  districts: DistrictCap;
  /** What it draws each turn. */
  electricity: number;
  /** The people it keeps when it raises units, `null` for a level that raises none. */
  recruitsAbove: number | null;
};

/** Something people want for, like `people::rules::Need` in the `core` crate. */
export type Need = "electricity" | "food" | "water" | "housing";

/** The people of a settlement, like `PeopleWire` in the `wasm_bridge` crate: the next turn as core forecasts it. */
export type PeopleMeta = {
  count: number;
  /** How many more there are next turn, or fewer. */
  change: number;
  /** What keeps them from growing as fast as they can, or has them leave, the most pressing first. */
  wants: Need[];
  /** Whether there is not enough to eat and drink for all of them: then none of it is taken. */
  starving: boolean;
  housing: HousingMeta;
  /** What they eat and drink each turn, whether or not there is enough of it. */
  meals: ResourceAmounts;
  /** What they change of the turn: their taxes, less what they do eat and drink. */
  changes: ResourceChanges;
};

/** How many people a settlement houses: itself, in its districts, and in its buildings at work. */
export type HousingMeta = { level: number; districts: number; buildings: number };

/** The small half of a projection, like `MetaWire` in the `wasm_bridge` crate. */
export type ProjectionMeta = {
  version: number;
  turn: number;
  viewer: number;
  /** Whether the whole map was asked for, by the debug menu: see `shownAs`. */
  wholeMap: boolean;
  activeNation: number;
  nations: NationMeta[];
  /** Those of `SettlementsBuffers`. */
  settlements: SettlementMeta[];
  /** What `BuildingsBuffers.kinds` index into, like `BuildingTemplateWire` in the `wasm_bridge` crate. */
  buildingTemplates: BuildingTemplateMeta[];
  /** What `UnitsBuffers.kinds` index into, like `UnitTemplateWire` in the `wasm_bridge` crate. */
  unitTemplates: UnitTemplateMeta[];
  /** The tiers of experience units go through, in order: none in a scenario without any. */
  tiers: TierMeta[];
  /** The raiders' lairs the viewer knows of: nothing in a scenario without raiders. */
  lairs: LairMeta[];
  /** What there is to research, in the order the scenario defines it: nothing in one without research. */
  technologies: TechnologyMeta[];
  /** What the player is told of the rules of combat, `null` in a scenario without any. */
  combat: CombatMeta | null;
  /** `null` while the game goes on. */
  outcome: Outcome | null;
  /** What there is to alert the viewer to, in the order its scripts raised them. */
  alerts: AlertMeta[];
  /** What the alerts scripts printed, and the errors they stopped on. */
  alertsLog: string[];
};

/** The rules of combat that show outside of a forecast, like `CombatWire` in the `wasm_bridge` crate. */
export type CombatMeta = {
  /** The companies fit to fight a unit takes to hold the ground around it. */
  zoneCompanies: number;
  /** The turns in a row without supply from which a unit cannot attack. */
  noAttack: number;
  /** From which none of its companies is fit to fight. */
  suppressed: number;
  /** From which it loses `loses` of them a turn, next to an enemy. */
  losing: number;
  loses: number;
};

/** What a unit of the viewer's can be ordered besides going somewhere, like `UnitOrdersWire` in the `wasm_bridge` crate. */
export type UnitOrders = {
  /** The enemies next to it, in sight. */
  targets: UnitTarget[];
  /** What it can take this turn by going there. */
  prizes: UnitPrize[];
  replacement: Replacement;
  /** What disbanding it gives back, as far as there is room. */
  returned: ResourceAmounts;
};

/** An enemy a unit has within reach, like `TargetWire`: what would come of attacking it, or why it cannot be. */
export type UnitTarget = { unit: number } & (
  { forecast: AttackForecast; refusal: null } | { forecast: null; refusal: string }
);

/**
 * Something of a rival's a unit can take, its settlement or else its outpost, or a lair it can destroy, like
 * `PrizeWire`: what would become of it, or why it cannot be.
 */
export type UnitPrize = {
  tile: number;
  settlement: number | null;
  outpost: number | null;
  lair: number | null;
} & ({ aftermath: Aftermath; refusal: null } | { aftermath: null; refusal: string });

/** `leaving` is out of 100 of its people, and `razed` whether its buildings go with it. */
export type Aftermath = { leaving: number; razed: boolean };

/** What would come of an attack, like `Forecast` in the `core` crate. Every chance is in percent. */
export type AttackForecast = {
  odds: number;
  /** What makes the odds: how the two compare first, then what shifts it. */
  factors: { factor: CombatFactor; shift: number }[];
  /** What the two make of it, company by company. */
  attack: number;
  defence: number;
  attackerLoses: LossChance[];
  defenderLoses: LossChance[];
  destroyed: number;
  /** That it is not destroyed, and has to fall back. */
  fallsBack: number;
  /** That the attacker can attack again, once the tile is cleared. */
  overruns: number;
  /** The companies earlier attacks of the turn cost it, each making it likelier to fall back. */
  worn: number;
  /** Whether it has nowhere to fall back to: all it has is suppressed instead. */
  cornered: boolean;
};

export type LossChance = { companies: number; percent: number };

/** What moves the odds, like `Factor::name` in the `core` crate. */
export type CombatFactor =
  | "strength"
  | "forest"
  | "hills"
  | "mountains"
  | "rough_ice"
  | "settlement"
  | "fort"
  | "dug_in"
  | "armor"
  | "pack"
  /** What the attacker learned, then what the defender did. */
  | "experience"
  | "defender_experience";

/** Replacing a company a unit lost, like `ReplacementWire` in the `wasm_bridge` crate. */
export type Replacement =
  /** It has all of them. */
  | { type: "noneLost" }
  /**
   * Whether the nation holds its cost is the client's to compare. `settlement` is the one its people leave, and
   * `experience` what the unit is left with once they are in.
   */
  | { type: "offered"; cost: ResourceAmounts; people: number; settlement: number; experience: number }
  | { type: "refused"; reason: string };

/** How pressing an alert is, like `AlertLevel` in the `scripting` crate. */
export type AlertLevel = "critical" | "warning" | "notice";

/** Something worth the player's attention, like `AlertWire` in the `wasm_bridge` crate. */
export type AlertMeta = {
  /** The same from one projection to the next for as long as it is raised, and no other alert's. */
  id: string;
  level: AlertLevel;
  /** One of `icons`, if its script spelled it right. */
  icon: string;
  title: string;
  /** The gist of it in figures. */
  figure: string | null;
  text: string | null;
  rows: AlertRow[];
  /** Where it leads, one after the other. */
  opens: AlertPlace[];
};

/** A line of an alert's details, like `AlertRowWire` in the `wasm_bridge` crate. */
export type AlertRow = {
  subject:
    | { type: "settlement"; settlement: number }
    | { type: "building"; building: number }
    /** A division, which may be no more: its type, and where it was. */
    | { type: "division"; division: string; col: number; row: number }
    | { type: "text"; text: string };
  /** What there is to add to its name. */
  note: string | null;
  figure: AlertFigure | null;
};

export type AlertFigure = { type: "amount"; value: number; of: number | null } | { type: "change"; change: number };

/** Where an alert leads, like `AlertPlaceWire` in the `wasm_bridge` crate. */
export type AlertPlace =
  | { type: "panel"; panel: AlertPanel }
  | { type: "settlement"; settlement: number; page: SettlementPage }
  | { type: "unit"; unit: number }
  /** A place on the map, whatever is there. */
  | { type: "tile"; col: number; row: number };

/** The panels an alert can lead to, like `AlertPanel` in the `scripting` crate. */
export type AlertPanel = "electricity" | "research";

/** The sides of a settlement the dock shows, like `SettlementPage` in the `scripting` crate. */
export type SettlementPage = "districts" | "balance" | "people" | "divisions" | "mayor";

/** Quantities of resources, by name: a cost, an upkeep, an output. */
export type ResourceAmounts = Partial<Record<Resource, number>>;

/** A level of a building template, like `BuildingLevelWire` in the `wasm_bridge` crate. */
export type BuildingLevelMeta = {
  /** What the level is drawn with: a frame of the `buildings` sheet, `{sprite}.png`. */
  sprite: string;
  /** What reaching the level costs: the construction for the first, an upgrade above. */
  cost: ResourceAmounts;
  /** Turns the works to reach it take. */
  turns: number;
  /** Per turn, while it works at this level. */
  maintenance: ResourceAmounts;
  production: ResourceAmounts;
  /** The people it houses, while it works. */
  housing: number;
  /** What its nation has more room for, while it works. */
  stores: ResourceAmounts;
  /** What an outpost does at this level, while it works; null for any other building. */
  outpost: OutpostLevelMeta | null;
};

/**
 * The figures of a building's level that a settlement or a whole nation may have otherwise than the scenario defines
 * them. What is made and taken each turn may be a fraction then: 5.5 are 5, then 6.
 */
export type BuildingFigures = Pick<BuildingLevelMeta, "cost" | "turns" | "maintenance" | "production" | "housing"> & {
  /** Only there for an outpost. */
  outpost?: OutpostLevelMeta;
};

/** What an outpost does, like `OutpostLevelWire` in the `wasm_bridge` crate. */
export type OutpostLevelMeta = {
  /** How far it carries supply on, in movement points. */
  supply: number | null;
  /** How far it watches around itself. */
  sight: number;
  /** Whether it opens the land next to it to extractors. */
  opensLand: boolean;
  /** Whether it stops the units and the supply of rivals next to it. */
  stopsRivals: boolean;
  /** By how much it lowers the odds of attacking a unit of its nation's on it. */
  shelters: number;
};

export type BuildingTemplateMeta = {
  /** What `constructBuilding` names it by: a scenario may give it the type of another. */
  id: string;
  type: string;
  /** The resource it extracts from the deposit it stands on, `null` for none. */
  deposit: Resource | null;
  /** The template of the outposts it stands beside, `null` for one that goes with none. */
  beside: string | null;
  /** Whether it is a lair of raiders', which nobody builds. */
  lair: boolean;
  /** Level n is `levels[n - 1]`. */
  levels: BuildingLevelMeta[];
};

export type UnitTemplateMeta = {
  /** What `raiseUnit` names it by. */
  id: string;
  type: string;
  /** Movement points per turn. */
  movement: number;
  sight: number;
  /** Companies a unit is recruited with. */
  companies: number;
  /** What each of them counts for, when it attacks and when it is attacked. */
  attack: number;
  defence: number;
  armored: boolean;
  /** Whether it gets over mountains. */
  climbs: boolean;
  /** What one takes every turn. */
  upkeep: ResourceAmounts;
  /** What raising one asks, `null` for one no settlement raises. */
  recruitment: { cost: ResourceAmounts; people: number; turns: number } | null;
};

/** A tier of experience, like `TierWire` in the `wasm_bridge` crate. */
export type TierMeta = {
  /** What an event names it by. */
  id: string;
  name: string;
  /** The experience it starts from. */
  from: number;
  /** How many chevrons tell it on the map. */
  chevrons: number;
  bonuses: TierBonuses;
};

/** What a tier gives, on top of a unit's own figures and nothing of the tiers before it. */
export type TierBonuses = {
  /** How much better the odds of its attacks are, and how much worse those of the attacks on it. */
  attack: number;
  defence: number;
  /** How many more suppressed companies recover every turn. */
  recovery: number;
  movement: number;
  sight: number;
  /** Added to the chance, in percent, of attacking again once the tile is cleared. */
  overruns: number;
  /** Whether it is dug in as soon as it stops, unless it attacked. */
  digsInAtOnce: boolean;
  /** The turns later each effect of being out of supply comes, like those of `CombatMeta`. */
  noAttack: number;
  suppressed: number;
  losing: number;
};

/** The entities of a projection, as parallel arrays. */
export type UnitsBuffers = {
  ids: Uint32Array;
  tiles: Uint32Array;
  owners: Uint16Array;
  /**
   * Its strength, like `Strength` in the `core` crate: every company, then those suppressed and those
   * lost. A rival's as much as the viewer's: a unit in sight is seen whole.
   */
  companies: Uint8Array;
  suppressed: Uint8Array;
  lost: Uint8Array;
  /** Indices into `ProjectionMeta.unitTemplates`, `UNKNOWN_UNIT_KIND` for a template nobody registered. */
  kinds: Uint8Array;
  /** Movement left this turn, counted in `HALF_POINTS`. */
  movementLeft: Uint8Array;
  /** The turns each has gone without supply, 0 for a rival's. */
  turnsUnsupplied: Uint8Array;
  /** The rank of each one's tier in `ProjectionMeta.tiers`, whoever's it is. */
  tiers: Uint8Array;
  /** What each has learned, 0 for a rival's. */
  experience: Uint32Array;
  /** `UnitState` bits. */
  states: Uint8Array;
};

/** Bits of `UnitsBuffers.states`, like `projection::unit_states` in the `core` crate. */
export const UnitState = {
  /** It has made its attack of the turn. Never set for a rival's. */
  HasAttacked: 1 << 0,
  /** It has dug in where it stands. */
  DugIn: 1 << 1,
} as const;

/**
 * How many of what the simulation counts movement in make a point, like `movement::POINT` in the `core`
 * crate: a step along a road costs half of one.
 */
export const HALF_POINTS = 2;

/** A unit whose template is unknown, like `projection::UNKNOWN_UNIT_KIND` in the `core` crate. */
export const UNKNOWN_UNIT_KIND = 0xff;

export type SettlementsBuffers = {
  ids: Uint32Array;
  tiles: Uint32Array;
  owners: Uint16Array;
  /** `SettlementStage` values. */
  stages: Uint8Array;
};

export type BuildingsBuffers = {
  ids: Uint32Array;
  tiles: Uint32Array;
  owners: Uint16Array;
  /** Indices into `ProjectionMeta.buildingTemplates`, `UNKNOWN_BUILDING_KIND` for a template nobody registered. */
  kinds: Uint8Array;
  /** 0 while a building is first being built. */
  levels: Uint8Array;
  /** `BuildingState` bits: its works, and for the viewer's own whether it runs. */
  states: Uint8Array;
  /** Turns its works have left, and take in all: zero without works, and for a rival's. */
  turnsLeft: Uint16Array;
  turnsTotal: Uint16Array;
};

/** Bits of `BuildingsBuffers.states`, like `projection::building_states` in the `core` crate. */
export const BuildingState = {
  /** Its first construction is under way: level 0, working nothing yet. */
  UnderConstruction: 1 << 0,
  /** An upgrade is under way: it works at its level meanwhile. */
  Upgrading: 1 << 1,
  /** Its upkeep went unpaid: it makes nothing. Never set for a rival's, like the next two. */
  Halted: 1 << 2,
  /** Its owner switched it off: it pays, makes and draws nothing. */
  SwitchedOff: 1 << 3,
  /** It went without electricity: it makes nothing. */
  Unpowered: 1 << 4,
} as const;

/** A building whose template is unknown, like `projection::UNKNOWN_BUILDING_KIND` in the `core` crate. */
export const UNKNOWN_BUILDING_KIND = 0xff;

/** The deposits the viewer knows of, like `projection::DepositsBuffers` in the `core` crate. */
export type DepositsBuffers = {
  ids: Uint32Array;
  tiles: Uint32Array;
  /** Indices into `RESOURCES`, `UNKNOWN_RESOURCE` for a deposit holding nothing. */
  resources: Uint8Array;
  /** 1 to `DEPOSIT_LEVELS`, 0 once exhausted. */
  levels: Uint8Array;
  /** The stock left, 0 for a deposit that springs back instead. */
  quantities: Uint32Array;
  /** What it recharges per turn, 0 for a stock. */
  recharges: Uint32Array;
  /** Turns its stock lasts at the rate it is drawn from, `NO_TURNS_LEFT` while nothing draws on it. */
  turnsLeft: Uint16Array;
};

/** Like `projection::UNKNOWN_RESOURCE` in the `core` crate. */
export const UNKNOWN_RESOURCE = 0xff;
/** Like `projection::NO_TURNS_LEFT` in the `core` crate. */
export const NO_TURNS_LEFT = 0xffff;
/** Like `resources::DEPOSIT_LEVELS` in the `core` crate: trace, deposit, rich. */
export const DEPOSIT_LEVELS = 3;

/** Everything the viewer can see, like `WorldSnapshot` in the `core` crate. */
export type WorldSnapshotData = {
  meta: ProjectionMeta;
  columns: number;
  rows: number;
  /** `TerrainKind` values, `Unknown` wherever the viewer has never explored. */
  terrain: Uint8Array;
  /** `Vegetation` values, `UNKNOWN_VEGETATION` wherever the viewer has never explored. */
  vegetation: Uint8Array;
  /** In meters, zeroed on tiles the viewer has never explored. */
  elevations: Int16Array;
  /** `TileVisibility` values. */
  visibility: Uint8Array;
  tileOwner: Uint16Array;
  /**
   * Nation whose sphere of influence holds each tile, `NO_NATION` where none or unknown: the
   * viewer's own everywhere, a rival's only once the tile is explored.
   */
  tileSphere: Uint16Array;
  tileFlags: Uint8Array;
  /** The edges a road leaves each tile by, streets included: see `HexMapData.roadMasks`. None where unexplored. */
  tileRoads: Uint8Array;
  units: UnitsBuffers;
  settlements: SettlementsBuffers;
  buildings: BuildingsBuffers;
  deposits: DepositsBuffers;
};

/**
 * What changed for the viewer, like `WorldDelta` in the `core` crate.
 *
 * The tile arrays are parallel to `tileIndices`, not to the map.
 */
export type WorldDeltaData = {
  meta: ProjectionMeta;
  /** Row-major indices of the tiles that changed, in ascending order. */
  tileIndices: Uint32Array;
  /** `TerrainKind` values of those tiles: a tile explored this turn stops being `Unknown`. */
  terrain: Uint8Array;
  /** `Vegetation` values of those tiles, like `terrain`. */
  vegetation: Uint8Array;
  elevations: Int16Array;
  visibility: Uint8Array;
  tileOwner: Uint16Array;
  /**
   * Nation whose sphere of influence holds each tile, `NO_NATION` where none or unknown: the
   * viewer's own everywhere, a rival's only once the tile is explored.
   */
  tileSphere: Uint16Array;
  tileFlags: Uint8Array;
  /** The edges a road leaves each tile by, streets included: see `HexMapData.roadMasks`. None where unexplored. */
  tileRoads: Uint8Array;
  units: UnitsBuffers;
  /** Units to drop: destroyed, or simply no longer in sight. */
  unitsRemoved: Uint32Array;
  settlements: SettlementsBuffers;
  settlementsRemoved: Uint32Array;
  buildings: BuildingsBuffers;
  buildingsRemoved: Uint32Array;
  /** Deposits on the changed tiles the viewer knows, those just explored mostly. None is ever removed. */
  deposits: DepositsBuffers;
};

/**
 * The tiles a unit can end its turn on, like `ReachableView` in the `wasm_bridge` crate: three
 * parallel arrays, `tiles` ascending and the unit's own tile among them, `parents` naming the tile
 * before each one on its cheapest path (the origin names itself). Built for the viewer, so it never
 * mentions a tile the viewer has not explored.
 */
export type ReachableData = {
  tiles: Uint32Array;
  /** What each takes to reach, counted in `HALF_POINTS`. */
  costs: Uint8Array;
  parents: Uint32Array;
};

/**
 * Either a catch-up or a whole new snapshot.
 *
 * Which one it is is the simulation's call, not the client's: there is one rule for it, in `core`.
 */
export type WorldProjection = { kind: "full"; snapshot: WorldSnapshotData } | { kind: "delta"; delta: WorldDeltaData };

/** Messages from the main thread to `gameSession.worker.ts`. */
export type GameSessionRequest =
  | { type: "start"; id: number; settings: NewGameSettings }
  | { type: "submit"; id: number; command: GameCommand }
  | { type: "endTurn"; id: number }
  /** With `wholeMap`, what the viewer cannot see is sent too. */
  | { type: "snapshot"; id: number; viewer: number; wholeMap: boolean }
  | { type: "project"; id: number; viewer: number; since: number; wholeMap: boolean }
  /** Where the viewer's unit can get to this turn. */
  | { type: "reachable"; id: number; viewer: number; unit: number }
  /** What the viewer's unit can be ordered besides that. */
  | { type: "unitOrders"; id: number; viewer: number; unit: number }
  /** What a node on `tile`, carrying supply `range` points on, would bring into the viewer's supply. */
  | { type: "supplyBrought"; id: number; viewer: number; tile: number; range: number }
  /** What each tile of the map is to a road of the viewer's. */
  | { type: "roadGround"; id: number; viewer: number }
  /** The best road through some tiles, the first being where it starts. */
  | { type: "roadRoute"; id: number; viewer: number; stops: Uint32Array }
  /** Stop the turn being resolved, between two steps. Never by terminating the worker. */
  | { type: "cancelTurn" };

/** Messages from `gameSession.worker.ts` to the main thread. */
export type GameSessionResponse =
  | { type: "ready"; id: number; localPlayer: number; turn: number; version: number }
  | { type: "accepted"; id: number; version: number }
  | { type: "rejected"; id: number; rejection: CommandRejection }
  | { type: "progress"; phase: TurnPhase; percent: number }
  | { type: "events"; events: GameEvent[] }
  | { type: "turnComplete"; id: number; turn: number; version: number }
  | { type: "turnCancelled"; id: number }
  /** It did not begin: nothing has changed. */
  | { type: "turnRefused"; id: number; refusal: TurnRefusal }
  | { type: "projection"; id: number; projection: WorldProjection }
  /** `null` for a unit the viewer does not own. */
  | { type: "reachable"; id: number; reach: ReachableData | null }
  | { type: "unitOrders"; id: number; orders: UnitOrders | null }
  /** Row-major indices, ascending: explored tiles only, for as much as the viewer knows. */
  | { type: "supplyBrought"; id: number; tiles: Uint32Array }
  /** `RoadGround` values, for as much as the viewer knows: empty in a scenario without roads to lay. */
  | { type: "roadGround"; id: number; ground: Uint8Array }
  /** `null` in a scenario without roads to lay. */
  | { type: "roadRoute"; id: number; route: RoadRoute | null }
  | { type: "error"; id: number | null; message: string };
