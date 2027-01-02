import type { MapDeposit } from "../../map/deposits";
import type { MapConstruction } from "../../map/constructions";
import type { MapEntity } from "../../map/entities";
import type { HexMapData, OffsetCoords } from "../../map/hexMap";
import { type MapNote, isOver } from "../../map/mapNotes";
import type { RaidRoute } from "../../map/raidRoutes";
import type { RoadSketch } from "../../map/roadSketch";
import { SvelteSet } from "svelte/reactivity";

import { DUEL_MAP, MAX_SEED } from "../../map/procgen/planetGenerator";
import type { ResourceStock, StoredResource } from "../resources";
import { DEFAULT_SCRIPTS } from "../scripts";
import { holdSession } from "../session/hotReload";
import type {
  CombatMeta,
  CommandRejection,
  Consequence,
  Deal,
  GameCommand,
  GameEvent,
  GridMeta,
  MarketMeta,
  NationMeta,
  NewGameSettings,
  ProjectionMeta,
  ReachableData,
  ResourceAmounts,
  ResourceChanges,
  SettlementPage,
  TechnologyMeta,
  TierMeta,
  TurnPhase,
  TurnRefusal,
  UnitOrders,
  WorldProjection,
} from "../session/protocol";
import {
  type AlertView,
  NOTHING_PUT_AWAY,
  type PutAway,
  type PutAwayEntry,
  alertsOf,
  putAwayEntries,
  putAwayFrom,
  stillPutAway,
  withPutAway,
} from "./alerts";
import {
  type AttackView,
  type MapTarget,
  type ReplacementView,
  attackViewOf,
  canStillAct,
  combatFor,
  fightNoteOf,
  mapTargetsOf,
  replacementOf,
  targetOn,
} from "./combat";
import { type ExperienceView, experienceOf } from "./experience";
import { type Capture, type PrizeView, captureNoteOf, captureOf, flaggedTilesOf, prizeOn } from "./conquest";
import { type GridBuilding, gridBuildingsOf, gridOf } from "./grid";
import {
  type Lens,
  type LensKind,
  NO_LENS,
  type ResourceFilter,
  knownNations,
  lensFiltered,
  lensToggled,
} from "./lens";
import { mapDepositsOf } from "./mapDeposits";
import { constructionsOf, mapEntitiesOf } from "./mapEntities";
import { boundedLots, dealWithin, marketOf, withLots } from "./market";
import {
  type SupplyMark,
  type UnitSupply,
  outpostChangesOf,
  outpostTemplateOf,
  supplyMarksOf,
  unitSupplyOf,
} from "./outposts";
import { type UnitPay, payrollOf, unitPayOf } from "./divisions";
import { type Ending, endingOf } from "./ending";
import { type EventOutcome, type EventView, consequencesOf, eventsOf, leavesToChance } from "./events";
import { type NationPeople, nationPeopleOf } from "./people";
import { type LairView, type SackReport, lairOn, raidRoutesOf, sackOf } from "./raiders";
import {
  type Discoveries,
  type DiscoveryReport,
  NO_DISCOVERIES,
  type ResearchView,
  afterReport,
  discoveryOf,
  discoveryReportOf,
  researchOf,
} from "./research";
import { type RoadToolState, createRoadTool } from "./roadTool.svelte";
import { type RoadDraft, mountainsOf, roadDraftOf, roadSketchOf, roadWorksOf, roadsOf } from "./roads";
import { type SettlementView, settlementViewOf } from "./settlement";
import { stocksOf } from "./stocks";
import { type TileView, tileDetailsOf, tileViewOf } from "./tileDetails";
import { type UnitView, type WorldState, applyProjection, toHexMapData } from "./worldState";

/** How many entries of the turn log are kept. */
const LOG_LENGTH = 40;

/**
 * How long a turn resolves before the player is told that it does, in milliseconds. Most take a few frames, over
 * which anything shown would be a flash.
 */
export const SLOW_TURN = 400;

/**
 * Something worth a line in the turn log, before anything decides how to word it.
 *
 * Kept raw on purpose: what the player reads is the view's business, and wording that lives next to
 * the logic is wording nobody finds when it needs changing.
 */
export type GameLogEntry =
  | { kind: "event"; event: GameEvent }
  | { kind: "rejected"; rejection: CommandRejection }
  | { kind: "turnRefused"; refusal: TurnRefusal }
  | { kind: "turnCancelled" }
  /** What an alerts script printed, or the error it stopped on. */
  | { kind: "alertsScript"; message: string };

/** The viewer's unit the player is giving orders to, with what the panel shows of it. */
export type SelectedUnit = {
  id: number;
  tile: number;
  unit: UnitView;
  supply: UnitSupply;
  pay: UnitPay;
  /** The rules of combat as they are for it, `null` in a scenario without any. */
  combat: CombatMeta | null;
  /** Whether it has nothing left to do this turn: nowhere to go, and nobody to attack. */
  spent: boolean;
  /** Replacing one of the companies it lost, `null` when it lost none. */
  replacement: ReplacementView | null;
  /** How far it is on its way up the tiers, `null` in a scenario without any. */
  experience: ExperienceView | null;
  /** Set aside for this turn by the player: `nextUnit` passes over it. UI state, nothing more. */
  skipped: boolean;
};

/**
 * The steps from the unit's tile to `tile`, destination last and origin left out - what a move
 * order takes - or `null` when the tile is out of reach. `tiles` is sorted, so the lookup is a
 * binary search and the walk follows `parents` back to the origin.
 */
export const pathTo = (reach: ReachableData, tile: number): number[] | null => {
  const position = (wanted: number): number | null => {
    let low = 0;
    let high = reach.tiles.length - 1;
    while (low <= high) {
      const middle = (low + high) >> 1;
      const found = reach.tiles[middle];
      if (found === wanted) {
        return middle;
      }
      if (found < wanted) {
        low = middle + 1;
      } else {
        high = middle - 1;
      }
    }
    return null;
  };
  let at = position(tile);
  if (at === null) {
    return null;
  }
  const path: number[] = [];
  while (reach.parents[at] !== reach.tiles[at]) {
    path.push(reach.tiles[at]);
    const parent = position(reach.parents[at]);
    if (parent === null) {
      return null;
    }
    at = parent;
  }
  return path.reverse();
};

/**
 * The game being played, as the client holds it.
 *
 * It owns the session worker and everything derived from what the simulation sends back. It owns no
 * rule: whether an order is legal is the simulation's to say, and a second opinion here is how the
 * two start to disagree.
 */
export type ActiveGame = {
  /** The projection the renderers draw, or `null` before the first one arrives. */
  readonly world: WorldState | null;
  /** The map the terrain renderer draws. A new object only when a full projection replaces it. */
  readonly map: HexMapData | null;
  /** Row-major indices of the tiles the last projection changed, `null` to repaint everything. */
  readonly dirtyTiles: Uint32Array | null;
  /**
   * The settlements the map renderer draws, rebuilt whole on every projection.
   *
   * Not derived from `world`: a delta patches its buffers in place, so nothing watching its
   * identity would ever re-run.
   */
  readonly entities: readonly MapEntity[];
  /** The viewer's works under way, for the construction overlay: rebuilt on every projection too. */
  readonly constructions: readonly MapConstruction[];
  /** What is left of each road the viewer is having laid, from the tile it has reached. */
  readonly roadWorks: readonly (readonly number[])[];
  /** The road tool, which takes the clicks on the map while it is out; `null` in a scenario with no roads to lay. */
  readonly roadTool: RoadToolState | null;
  /** Take the road tool out, in the place of the inspected tile, or put it away. */
  toggleRoadTool: () => void;
  /** Forget the road being planned, the tool staying out for another. */
  dropRoad: () => void;
  /** What the map draws of the road being planned, `null` while the tool is put away. */
  readonly roadSketch: RoadSketch | null;
  /** What the bar under the map tells of it, likewise. */
  readonly roadDraft: RoadDraft | null;
  /** Order the road being planned. A refusal lands in the turn log, and leaves it as it was. */
  orderRoad: () => Promise<void>;
  /** The deposits the map draws on the ground, rebuilt on every projection for the same reason. */
  readonly deposits: readonly MapDeposit[];
  /** The nation being played, whose eyes everything is seen through. */
  readonly viewer: number;
  /** Stable across turns and hot reloads, used for cosmetic choices. */
  readonly seed: number;
  readonly turn: number;
  /** The viewer's own stockpiles, every resource present even when it holds none. */
  readonly stocks: Record<StoredResource, ResourceStock>;
  /** The viewer's own electricity, which no stockpile holds. */
  readonly grid: GridMeta;
  /** The people of the viewer's settlements, all together. */
  readonly people: NationPeople;
  /** The tiers units climb as they learn, none in a scenario without experience. */
  readonly tiers: readonly TierMeta[];
  /** The viewer's buildings that make or draw it, for the grid panel. */
  readonly gridBuildings: readonly GridBuilding[];
  /** What the viewer's outposts change of the next turn, all together. */
  readonly outpostChanges: ResourceChanges;
  /** What the viewer's divisions take of the next turn, all together. */
  readonly divisionUpkeep: ResourceAmounts;
  /** What the supply lens marks: what supply comes from, and what goes without. */
  readonly supplyMarks: readonly SupplyMark[];
  /** Whether the grid panel is open: the player's doing, or a turn's that cannot end without it. */
  readonly gridOpen: boolean;
  /** What there is to alert the player to, the most pressing first, but for what they put away. */
  readonly alerts: readonly AlertView[];
  /**
   * Put an alert away, until it is more pressing, leads somewhere new, or is over and raised again. Nothing for
   * one that is going wrong now: it stays.
   */
  putAway: (alert: string) => void;
  /** Open the grid panel or close it: what is over the map, and would hide it, makes way for it. */
  toggleGrid: () => void;
  closeGrid: () => void;
  /** The events that wait for an answer, the oldest first: no turn ends before they all have one. */
  readonly events: readonly EventView[];
  /** What came of the last answer, when it left something to chance: until the player has seen it. */
  readonly eventOutcome: EventOutcome | null;
  /** Whether either is on the screen: until the player puts it aside, or opens something else over the map. */
  readonly eventShown: boolean;
  /** Bring the events back, or put them aside to look at the map. An outcome put aside was seen. */
  showEvent: (shown: boolean) => void;
  /** What raiders did to a settlement of the viewer's as the turn resolved, until the player has read it. */
  readonly sackReport: SackReport | null;
  /** Put that report away: the next one shows, if another settlement was sacked too. */
  closeSackReport: () => void;
  /** The technology just discovered, in the middle of a turn as well, until the player has read of it. */
  readonly discoveryReport: DiscoveryReport | null;
  /** Put that report away, as opening the research screen does: the next one shows, if another was discovered too. */
  closeDiscoveryReport: () => void;
  /** Answer the first of the events with one of its options, by its ID. A refusal lands in the turn log. */
  answerEvent: (option: string) => Promise<void>;
  /** The market as the viewer has it, `null` in a scenario without one. */
  readonly market: MarketMeta | null;
  /** Whether the trading desk is open, over the map. */
  readonly marketOpen: boolean;
  toggleMarket: () => void;
  closeMarket: () => void;
  /** What the viewer knows and learns, `null` in a scenario without research. */
  readonly research: ResearchView | null;
  /** Whether the research screen is open, over the map. The trading desk and it take each other's place. */
  readonly researchOpen: boolean;
  /** The technology it was last opened on, if any. */
  readonly soughtTechnology: string | null;
  toggleResearch: () => void;
  /** Open the research screen on a technology. */
  seekTechnology: (technology: string) => void;
  closeResearch: () => void;
  /** Research these technologies one after the other, and nothing else. A refusal lands in the turn log. */
  orderResearch: (queue: readonly string[]) => Promise<void>;
  /** The deal being made up at the desk, no more of it than can be bought and sold now. Closing the desk keeps it. */
  readonly deal: Deal;
  /** Have so many lots of a good in that deal, or as many as can be: bought above zero, sold below. */
  putInDeal: (resource: StoredResource, lots: number) => void;
  /** Make that deal, for another to be made up. A refusal lands in the turn log, and leaves it as it was. */
  makeDeal: () => Promise<void>;
  /** Make a deal at once, whatever is being made up at the desk. A refusal lands in the turn log. */
  orderTrade: (deal: Deal) => Promise<void>;
  readonly selected: SelectedUnit | null;
  /**
   * Where the selected unit can get to this turn, as the simulation answered, or `null` while
   * nothing is selected or the answer has not come back. Drawn over the map, never decided here.
   */
  readonly reach: ReachableData | null;
  /** The steps to the hovered tile when it is in reach, for the map to preview; `null` otherwise. */
  readonly previewPath: readonly number[] | null;
  /** The enemies the selected unit can attack, for the map to mark with the odds of it. */
  readonly targets: readonly MapTarget[];
  /** The attack the pointer is on, for the card beside the enemy: none while the sheet is open on the same one. */
  readonly pointedAttack: AttackView | null;
  /** The tiles of what the selected unit can take by going there. */
  readonly prizes: readonly number[];
  /** What there is to take on the hovered tile, or why the unit cannot. */
  readonly pointedPrize: PrizeView | null;
  /** The same, when it is a raiders' lair: what is known of it. */
  readonly pointedLair: LairView | null;
  /** The attack open in the sheet, `null` while it is closed. */
  readonly attack: AttackView | null;
  closeAttack: () => void;
  /** Make the attack open in the sheet. A refusal lands in the turn log. */
  orderAttack: () => Promise<void>;
  /** Replace one of the companies the selected unit lost. A refusal lands in the turn log. */
  orderReplacement: () => Promise<void>;
  /** The raids the viewer was told of, and where each comes from, until they are over. */
  readonly raidRoutes: readonly RaidRoute[];
  /** What the viewer's attacks have just come to, written on the map until it fades. */
  readonly notes: readonly MapNote[];
  /**
   * The tiles a node being considered on the tile shown would bring into supply, as the simulation answered;
   * `null` while none is.
   */
  readonly supplyPreview: Uint32Array | null;
  /** Consider a node carrying supply `range` points on, on a tile; `null` once it no longer is. */
  previewSupply: (tile: number, range: number | null) => Promise<void>;
  /** A tile worth framing the camera on, such as the viewer's unit when a new game starts. */
  readonly focusTile: number | null;
  /** Where the camera was last left in this game, `null` before it was anywhere. */
  readonly camera: CameraPlace | null;
  placeCamera: (place: CameraPlace) => void;
  readonly phase: TurnPhase | null;
  readonly percent: number;
  /**
   * Whether the turn being resolved takes long enough to say so. The orders given while it resolves are ignored
   * from its very start.
   */
  readonly slowTurn: boolean;
  /** Whether the game is over: there is nothing more to order. */
  readonly over: boolean;
  /** How it ended for the viewer, `null` while they are in it. */
  readonly ending: Ending | null;
  /** Whether that is on the screen: until the player puts it away, and again when they ask for it. */
  readonly endingShown: boolean;
  showEnding: (shown: boolean) => void;
  readonly starting: boolean;
  readonly error: string | null;
  readonly log: readonly GameLogEntry[];

  /** Start playing: a new game, or the one a hot reload interrupted. */
  open: () => Promise<void>;
  /** Start a new game on a random seed. */
  startNewGame: () => Promise<void>;
  start: (settings: NewGameSettings) => Promise<void>;
  /**
   * Resolve a turn, and catch up with everything it changed. A refusal to begin it lands in the turn log, and
   * opens the panel that settles it.
   */
  endTurn: () => Promise<void>;
  /** Stop the turn in progress between two phases. */
  cancelTurn: () => void;
  /**
   * What a left click does: select the viewer's unit on the tile, open the sheet on an enemy the selected one has
   * within reach, or show the tile, as `showTile` does. A click on the unit already selected, or on the enemy the
   * sheet is open on, shows the ground under it, which it would otherwise hide. With the road tool out, it picks a
   * tile for the road instead, one to pass by with `shift` held.
   */
  selectOrInspect: (tile: OffsetCoords, shift?: boolean) => Promise<void>;
  /**
   * What a right click does: have the selected unit attack the enemy on the tile, or go there. Nothing without one
   * selected, nor with the road tool out.
   */
  orderTo: (tile: OffsetCoords) => Promise<void>;
  /** The tile the inspector bar describes, `null` when none is inspected. */
  readonly inspected: TileView | null;
  /** The raiders' lair on that tile, which a card beside it tells of rather than the bar. */
  readonly inspectedLair: LairView | null;
  /** The settlement of the viewer's open in the dock, `null` while it is closed. */
  readonly settlement: SettlementView | null;
  /** Which of that settlement's seven tiles is in hand: described under them, and what its orders are for. */
  readonly inHand: TileView | null;
  /** Which side of that settlement the dock shows: its districts again whenever another tile is taken in hand. */
  readonly settlementPage: SettlementPage;
  showSettlementPage: (page: SettlementPage) => void;
  /**
   * Open one of the viewer's settlements in the dock, with one of its tiles in hand - its own, by default - and
   * on one of its sides, its districts by default.
   */
  openSettlement: (settlement: number, tile?: number, page?: SettlementPage) => void;
  closeSettlement: () => void;
  /** Order a building of `template` on a tile, an outpost or not. A refusal lands in the turn log. */
  orderBuild: (tile: number, template: string) => Promise<void>;
  /** Order the next level of a tile's building. A refusal lands in the turn log. */
  orderUpgrade: (tile: number) => Promise<void>;
  /** Demolish the building on a tile. A refusal lands in the turn log. */
  orderDemolish: (tile: number) => Promise<void>;
  /** Have the settlement next to a tile lay a district out on it. A refusal lands in the turn log. */
  orderDistrict: (tile: number) => Promise<void>;
  /** Raise a settlement to its next level. A refusal lands in the turn log. */
  orderRaise: (settlement: number) => Promise<void>;
  /** Have a settlement raise a division of `template`. A refusal lands in the turn log. */
  orderDivision: (settlement: number, template: string) => Promise<void>;
  /** Disband the selected unit, for nothing back. A refusal lands in the turn log. */
  orderDisband: () => Promise<void>;
  /** Switch buildings of the viewer's on or off, all at once. A refusal lands in the turn log. */
  orderSwitch: (buildings: readonly number[], on: boolean) => Promise<void>;
  /**
   * Show a tile, by its index: in the dock when it is one of the open settlement's, in the inspector bar
   * otherwise.
   */
  showTile: (tile: number) => void;
  closeInspection: () => void;
  /** Select one of the viewer's units, wherever it is: nothing for one that is not theirs, or is no more. */
  selectUnit: (unit: number) => Promise<void>;
  deselectUnit: () => void;
  /**
   * What Escape does, the last thing opened first: close the trading desk, else put the report of a sack away, else the events aside, else close the
   * grid panel, else drop the road being planned, else put the road tool away, else close the inspected tile, else the attack sheet, else the settlement, else
   * deselect the unit, else the lens.
   */
  escape: () => void;
  /** The tile under the pointer, `null` once it leaves the map: what the path preview follows. */
  hoverTile: (tile: OffsetCoords | null) => void;
  /** Set the selected unit aside for this turn and go to the next one that can still act. */
  skipUnit: () => void;
  /**
   * Select the next of the viewer's units that still has something to do and was not skipped, after the
   * selected one in the simulation's order, and frame the camera on it. Nothing when none is left.
   */
  nextUnit: () => void;
  /** Whether `nextUnit` has somewhere to go. */
  readonly hasNextUnit: boolean;
  /** How the map is looked at. Kept from turn to turn, back to none on a new game. */
  readonly lens: Lens;
  /** Switch a lens on, or off when it already is. */
  toggleLens: (kind: LensKind) => void;
  /** Narrow the resource lens to one resource, or widen it back to all. Nothing in any other lens. */
  filterResources: (filter: ResourceFilter) => void;
  /** The nations the political lens names, the viewer's first: see `knownNations`. */
  readonly knownNations: readonly NationMeta[];
  /**
   * Whether the map shows everything, for debugging: what the viewer never saw, and the units out of its sight.
   * It changes nothing of what the viewer knows, nor of what it can order. Kept from game to game.
   */
  readonly wholeMap: boolean;
  toggleWholeMap: () => Promise<void>;
  /** Release the session worker. */
  dispose: () => void;
};

/** Where the camera is over the map: the middle of the view, in the map's own units, and how close it is. */
export type CameraPlace = { x: number; y: number; zoom: number };

/** What can be open over the map, one in the place of the other. */
type OverMap = "market" | "research";

/** How the player was looking at the game, for a hot reload to leave it as it was. */
type KeptView = {
  viewer: number;
  seed: number;
  camera: CameraPlace | null;
  log: readonly GameLogEntry[];
  selectedUnit: number | null;
  attacked: number | null;
  inspectedTile: number | null;
  openId: number | null;
  handTile: number | null;
  settlementPage: SettlementPage;
  putAway: readonly PutAwayEntry[];
  alertsLog: readonly string[];
  gridOpen: boolean;
  over: OverMap | null;
  eventsAside: boolean;
  eventOutcome: EventOutcome | null;
  sacks: readonly SackReport[];
  discoveries: Discoveries;
  deal: Deal;
  lens: Lens;
  endingSeen: boolean;
  wholeMap: boolean;
  skipped: readonly number[];
  justExhausted: readonly number[];
};

const randomSeed = () => Math.floor(Math.random() * (MAX_SEED + 1));

export const createActiveGame = (): ActiveGame => {
  const { session, kept, caughtUp, release } = holdSession((): KeptView => ({
    viewer,
    seed,
    camera,
    log: $state.snapshot(log),
    selectedUnit,
    attacked,
    inspectedTile,
    openId,
    handTile,
    settlementPage,
    putAway: putAwayEntries(putAway),
    alertsLog,
    gridOpen,
    over,
    eventsAside,
    eventOutcome,
    sacks,
    discoveries,
    deal: madeUp,
    lens,
    endingSeen,
    wholeMap,
    skipped: [...skipped],
    justExhausted: [...justExhausted],
  }));

  let world = $state.raw<WorldState | null>(null);
  /**
   * The world's turn, nations and stockpiles, held apart from `world`.
   *
   * A delta patches the world's buffers in place, so its identity never changes and nothing reading
   * it would re-render. Every projection brings a fresh `meta` object, which is what the UI watches.
   */
  let meta = $state.raw<ProjectionMeta | null>(null);
  let map = $state.raw<HexMapData | null>(null);
  let dirtyTiles = $state.raw<Uint32Array | null>(null);
  let entities = $state.raw<readonly MapEntity[]>([]);
  let constructions = $state.raw<readonly MapConstruction[]>([]);
  let deposits = $state.raw<readonly MapDeposit[]>([]);
  let seed = $state(kept?.seed ?? 0);
  let viewer = $state(kept?.viewer ?? 0);

  let phase = $state<TurnPhase | null>(null);
  let percent = $state(0);
  let resolving = $state(false);
  let slowTurn = $state(false);
  let starting = $state(false);
  let error = $state<string | null>(null);
  let log = $state<GameLogEntry[]>([...(kept?.log ?? [])]);
  let selectedUnit = $state<number | null>(kept?.selectedUnit ?? null);
  /** The enemy the attack sheet is open on. */
  let attacked = $state<number | null>(kept?.attacked ?? null);
  let inspectedTile = $state<number | null>(kept?.inspectedTile ?? null);
  let openId = $state<number | null>(kept?.openId ?? null);
  let handTile = $state<number | null>(kept?.handTile ?? null);
  let settlementPage = $state<SettlementPage>(kept?.settlementPage ?? "districts");
  let putAway = $state.raw<PutAway>(kept ? putAwayFrom(kept.putAway) : NOTHING_PUT_AWAY);
  /** What the alerts scripts said last: they run on every projection, and say the same thing for a while. */
  let alertsLog: readonly string[] = kept?.alertsLog ?? [];
  let gridOpen = $state(kept?.gridOpen ?? false);
  let over = $state<OverMap | null>(kept?.over ?? null);
  let eventsAside = $state(kept?.eventsAside ?? false);
  let eventOutcome = $state.raw<EventOutcome | null>(kept?.eventOutcome ?? null);
  /** The settlements sacked, until the player has read of each. */
  let sacks = $state.raw<readonly SackReport[]>(kept?.sacks ?? []);
  let discoveries = $state.raw<Discoveries>(kept?.discoveries ?? NO_DISCOVERIES);
  /** What came of the last answer, told ahead of the answer being accepted. */
  let came: readonly Consequence[] = [];
  let soughtTechnology = $state<string | null>(null);
  /** The deal as it was made up: a turn may leave less to sell since, or less room. */
  let madeUp = $state.raw<Deal>(kept?.deal ?? {});
  let focusTile = $state<number | null>(null);
  let reach = $state.raw<ReachableData | null>(null);
  /** What else the selected unit can be ordered, and which it was asked for: another may be selected since. */
  let unitOrders = $state.raw<(UnitOrders & { of: number }) | null>(null);
  let notes = $state.raw<readonly MapNote[]>([]);
  let hoveredIndex = $state<number | null>(null);
  let supplyPreview = $state.raw<{ tile: number; tiles: Uint32Array } | null>(null);
  let lens = $state.raw<Lens>(kept?.lens ?? NO_LENS);
  let endingSeen = $state(kept?.endingSeen ?? false);
  let wholeMap = $state(kept?.wholeMap ?? false);
  /** Only read when a map is shown: nothing follows it. */
  let camera: CameraPlace | null = kept?.camera ?? null;

  // a delta patches the world in place: the projection's fresh `meta` is what says these may have changed
  const inspected = $derived(inspectedTile !== null && world && meta ? tileViewOf(world, inspectedTile, viewer) : null);
  const settlement = $derived(openId !== null && world && meta ? settlementViewOf(world, openId) : null);
  const supplyMarks = $derived(world && meta ? supplyMarksOf(world) : []);
  const alerts = $derived(world && meta ? alertsOf(world, putAway) : []);
  const ending = $derived(endingOf(meta));
  const events = $derived(world && meta ? eventsOf(world, stocksOf(meta, viewer)) : []);
  /** Whether there is room over the map for what the turn brought. */
  const uncovered = $derived(over === null && (ending === null || endingSeen));
  const sackReport = $derived(uncovered ? (sacks.at(0) ?? null) : null);
  const sacksRead = $derived(uncovered && sackReport === null);
  /** Whether what came of the last answer is on the screen: what was discovered with it is told after. */
  const outcomeShown = $derived(eventOutcome !== null && !eventsAside && sacksRead);
  const discoveryReport = $derived(sacksRead && !outcomeShown ? discoveryReportOf(discoveries) : null);
  const eventShown = $derived(
    outcomeShown || (events.length > 0 && !eventsAside && sacksRead && discoveryReport === null),
  );
  const inspectedLair = $derived(inspectedTile !== null && world && meta ? lairOn(world, inspectedTile) : null);
  const raidRoutes = $derived(raidRoutesOf(meta));
  const market = $derived(marketOf(meta));
  const research = $derived(researchOf(meta));
  const deal = $derived(dealWithin(market, madeUp, stocksOf(meta, viewer)));
  const roadTool = createRoadTool({
    ground: () => session.roadGround(viewer),
    route: (stops) => session.roadRoute(viewer, stops),
  });
  const mountains = $derived(mountainsOf(roadTool));
  const roadSketch = $derived(roadSketchOf(roadTool, mountains));
  const roadWorks = $derived(roadWorksOf(meta));
  const roadDraft = $derived(
    roadTool.on && world && meta ? roadDraftOf(world, roadTool, stocksOf(meta, viewer)) : null,
  );
  const inHand = $derived(settlement?.ring.find(({ details }) => details.index === handTile) ?? null);

  /** Units set aside by the player this turn. Cleared when the turn ends, like their points refill. */
  const skipped = new SvelteSet<number>(kept?.skipped);
  /**
   * The viewer's deposits that ran dry in the turn last resolved, as its events told: the map shows
   * them going for that one turn. Forgotten when the next turn is ended.
   */
  const justExhausted = new SvelteSet<number>(kept?.justExhausted);
  /** The latest request of what the unit can be ordered: an older answer arriving late must not overwrite a newer one. */
  let ordersRequest = 0;
  /** The latest supply preview asked for, or given up: likewise. */
  let previewRequest = 0;
  let nextNote = 0;
  /** What the viewer took, told on the map once the projection that goes with it is applied. */
  let captures: Capture[] = [];
  /** What was sacked, likewise. */
  let sacked: SackReport[] = [];
  /** What was discovered, likewise. */
  let discovered: TechnologyMeta[] = [];

  const note = (written: Pick<MapNote, "words" | "trail" | "glow">) => {
    const now = performance.now();
    notes = [...notes.filter((standing) => !isOver(standing, now)), { id: nextNote++, since: now, ...written }];
  };

  const record = (entries: GameLogEntry[]) => {
    if (entries.length > 0) {
      log = [...log, ...entries].slice(-LOG_LENGTH);
    }
  };

  const fail = (thrown: unknown) => {
    error = thrown instanceof Error ? thrown.message : String(thrown);
  };

  /** What the simulation answered for the unit selected now. */
  const currentOrders = $derived(unitOrders?.of === selectedUnit ? unitOrders : null);
  /** An attack of the selected unit's on a unit, if it has it within reach. */
  const attackOn = (target: number | null): AttackView | null => {
    // read `meta` for the same reason as `selected`, below; and the pointer gives no orders while it draws a road
    if (selectedUnit === null || target === null || !world || !meta || roadTool.on) {
      return null;
    }
    const attacker = world.units.get(selectedUnit);
    return attacker ? attackViewOf(world, currentOrders, attacker, target) : null;
  };
  const targets = $derived(world && meta && !roadTool.on ? mapTargetsOf(world, currentOrders) : []);
  const attack = $derived(attackOn(attacked));
  const pointedAttack = $derived.by(() => {
    const target = world && meta && hoveredIndex !== null ? targetOn(world, currentOrders, hoveredIndex) : null;
    return target === attack?.target.id ? null : attackOn(target);
  });
  const prizes = $derived(world && meta && !roadTool.on ? flaggedTilesOf(currentOrders) : []);
  const pointedPrize = $derived(
    world && meta && !roadTool.on && hoveredIndex !== null ? prizeOn(world, currentOrders, hoveredIndex) : null,
  );
  const pointedLair = $derived(
    world && meta && pointedPrize?.kind === "lair" ? lairOn(world, pointedPrize.tile) : null,
  );

  const select = (unit: number | null) => {
    selectedUnit = unit;
    attacked = null;
    if (unit === null) {
      reach = null;
      unitOrders = null;
    }
  };

  /**
   * The viewer's units with something left to do this turn, in the simulation's order, starting
   * after `after` and wrapping around. The player says who waits.
   */
  const actionable = (after: number | null): UnitView[] => {
    if (!world) {
      return [];
    }
    const current = world;
    const own = [...world.units.values()].filter(
      (unit) => unit.owner === viewer && !skipped.has(unit.id) && canStillAct(current, unit),
    );
    if (after === null) {
      return own;
    }
    const index = own.findIndex((unit) => unit.id > after);
    return index < 0 ? own : [...own.slice(index), ...own.slice(0, index)];
  };

  const selectNext = () => {
    const [next] = actionable(selectedUnit);
    if (!next) {
      return;
    }
    select(next.id);
    focusTile = next.tile;
    void refreshOrders();
  };

  /**
   * Fold a projection into what is drawn.
   *
   * A full one replaces the map and the world, so both renderers draw themselves anew; a delta
   * patches their buffers in place and hands them the tiles to repaint.
   */
  const apply = (projection: WorldProjection) => {
    const applied = applyProjection(world, projection);
    if (projection.kind === "full") {
      map = toHexMapData(applied.state);
    }
    if (!world) {
      // the viewer's own unit: at turn 1 it is the only thing there is to look at
      const own = [...applied.state.units.values()].find(({ owner }) => owner === viewer);
      focusTile = own?.tile ?? null;
    }
    world = applied.state;
    // a new object on every projection, unlike the world it belongs to
    meta = applied.state.meta;
    dirtyTiles = applied.dirtyTiles;
    if (selectedUnit !== null && !world.units.has(selectedUnit)) {
      // it fell: another may take its ID
      select(null);
    }
    if (openId !== null && world.settlements.get(openId)?.owner !== viewer) {
      // a rival has it
      openId = null;
    }
    captures.forEach((capture) => note(captureNoteOf(applied.state, capture)));
    captures = [];
    if (sacked.length > 0) {
      sacks = [...sacks, ...sacked];
      sacked = [];
    }
    if (discovered.length > 0) {
      discoveries = { ...discoveries, technologies: [...discoveries.technologies, ...discovered] };
      discovered = [];
    }
    if (meta.outcome) {
      // what has ended is all there is to see
      over = null;
    }
    // settlements are sparse: rebuilding the list costs less than tracking which ones moved
    entities = mapEntitiesOf(applied.state);
    constructions = constructionsOf(applied.state);
    deposits = mapDepositsOf(applied.state, justExhausted);
    putAway = stillPutAway(putAway, meta.alerts);
    const said = alertsLog;
    alertsLog = meta.alertsLog;
    record(alertsLog.filter((line) => !said.includes(line)).map((message) => ({ kind: "alertsScript", message })));
  };

  /**
   * Ask the simulation what the selected unit can be ordered: where it can get to, and the rest. Asked again after
   * every order and every projection applied, since both can move the answers.
   */
  const refreshOrders = async () => {
    const request = ++ordersRequest;
    const unit = selectedUnit;
    if (unit === null || !world) {
      reach = null;
      unitOrders = null;
      return;
    }
    const [reached, others] = await Promise.all([session.reachable(viewer, unit), session.unitOrders(viewer, unit)]);
    if (request === ordersRequest) {
      reach = reached;
      unitOrders = others && { ...others, of: unit };
    }
  };

  /** Catch up with everything that changed since the projection currently drawn. */
  const catchUp = async (since: number) => {
    apply(await session.project(viewer, since, wholeMap));
    roadTool.refresh();
    await refreshOrders();
  };

  const takeInHand = (tile: number) => {
    if (tile !== handTile) {
      handTile = tile;
      settlementPage = "districts";
    }
  };

  const showTile = (tile: number) => {
    if (settlement?.ring.some(({ details }) => details.index === tile)) {
      takeInHand(tile);
      inspectedTile = null;
    } else {
      inspectedTile = tile;
      // the bar has room for one of them
      roadTool.close();
    }
  };

  const unsubscribe = session.subscribe((notification) => {
    switch (notification.type) {
      case "progress":
        phase = notification.phase;
        percent = notification.percent;
        break;
      case "events":
        record(notification.events.map((event) => ({ kind: "event", event })));
        for (const event of notification.events) {
          if (event.type === "depositExhausted" && event.nation === viewer) {
            justExhausted.add(event.deposit);
          } else if (event.type === "unitAttacked" && event.attacker.nation === viewer) {
            note({ ...fightNoteOf(event), glow: null });
          } else if (event.type === "incidentAnswered" && event.nation === viewer) {
            came = event.came;
          }
          const capture = world && captureOf(world, event);
          if (capture) {
            captures.push(capture);
          }
          const sack = world && sackOf(world, event);
          if (sack) {
            sacked.push(sack);
          }
          const discovery = meta && discoveryOf(meta, event);
          if (discovery) {
            discovered.push(discovery);
          }
        }
        break;
      case "error":
        error = notification.message;
        break;
    }
  });

  const closeDiscoveryReport = () => {
    if (discoveryReport) {
      discoveries = afterReport(discoveries);
    }
  };

  const forgetPreview = () => {
    previewRequest++;
    supplyPreview = null;
  };

  /**
   * Give an order, and catch up with what it changed - or tell the turn log why it was refused. `given` is called
   * once it is accepted, before anything it changed shows.
   */
  const order = async (command: GameCommand, given?: () => void) => {
    forgetPreview();
    const rejection = await session.submit(command);
    if (rejection) {
      record([{ kind: "rejected", rejection }]);
      return;
    }
    given?.();
    if (meta) {
      await catchUp(meta.version);
    }
  };

  /** Have the selected unit attack another. The sheet closes: what came of it is on the map. */
  const fight = async (target: number) => {
    if (!resolving && selectedUnit !== null) {
      await order({ type: "attackUnit", unit: selectedUnit, target }, () => (attacked = null));
    }
  };

  const start = async (settings: NewGameSettings) => {
    starting = true;
    error = null;
    log = [];
    world = null;
    meta = null;
    map = null;
    dirtyTiles = null;
    entities = [];
    constructions = [];
    deposits = [];
    select(null);
    notes = [];
    captures = [];
    sacked = [];
    sacks = [];
    discovered = [];
    discoveries = NO_DISCOVERIES;
    endingSeen = false;
    forgetPreview();
    roadTool.close();
    hoveredIndex = null;
    skipped.clear();
    justExhausted.clear();
    focusTile = null;
    camera = null;
    inspectedTile = null;
    openId = null;
    handTile = null;
    settlementPage = "districts";
    putAway = NOTHING_PUT_AWAY;
    alertsLog = [];
    gridOpen = false;
    over = null;
    eventsAside = false;
    eventOutcome = null;
    madeUp = {};
    lens = NO_LENS;
    try {
      const ready = await session.start(settings);
      seed = settings.seed;
      viewer = ready.localPlayer;
      apply(await session.snapshot(ready.localPlayer, wholeMap));
    } catch (startError) {
      fail(startError);
    } finally {
      starting = false;
    }
  };

  // TODO: one against one, until there is a new-game screen to choose the map
  const startNewGame = () => start({ seed: randomSeed(), ...DUEL_MAP, scripts: DEFAULT_SCRIPTS });

  const open = async () => {
    if (!kept) {
      await startNewGame();
      return;
    }
    starting = true;
    try {
      await caughtUp;
      apply(await session.snapshot(viewer, wholeMap));
      await refreshOrders();
    } catch (lost) {
      console.warn("The game in progress could not be kept through the reload:", lost);
      await startNewGame();
    } finally {
      starting = false;
    }
  };

  return {
    get world() {
      return world;
    },
    get map() {
      return map;
    },
    get dirtyTiles() {
      return dirtyTiles;
    },
    get entities() {
      return entities;
    },
    get constructions() {
      return constructions;
    },
    get roadWorks() {
      return roadWorks;
    },
    get roadTool() {
      return roadsOf(meta) ? roadTool : null;
    },
    get roadSketch() {
      return roadSketch;
    },
    get roadDraft() {
      return roadDraft;
    },
    get deposits() {
      return deposits;
    },
    get seed() {
      return seed;
    },
    get viewer() {
      return viewer;
    },
    get turn() {
      return meta?.turn ?? 0;
    },
    get stocks() {
      return stocksOf(meta, viewer);
    },
    get grid() {
      return gridOf(meta, viewer);
    },
    get tiers() {
      return meta?.tiers ?? [];
    },
    get people() {
      return nationPeopleOf(meta);
    },
    get gridBuildings() {
      // read `meta` for the same reason as `selected`, below
      return world && meta ? gridBuildingsOf(world) : [];
    },
    get outpostChanges() {
      return outpostChangesOf(meta);
    },
    get divisionUpkeep() {
      return payrollOf(meta).paid;
    },
    get supplyMarks() {
      return supplyMarks;
    },
    get supplyPreview() {
      // the tile it was asked for may have been put away since
      const shown = supplyPreview?.tile;
      return shown !== undefined && (shown === inspectedTile || shown === inHand?.details.index)
        ? (supplyPreview?.tiles ?? null)
        : null;
    },
    get gridOpen() {
      return gridOpen;
    },
    get market() {
      return market;
    },
    get marketOpen() {
      return over === "market" && market !== null;
    },
    get research() {
      return research;
    },
    get researchOpen() {
      return over === "research" && research !== null;
    },
    get events() {
      return events;
    },
    get eventOutcome() {
      return eventOutcome;
    },
    get eventShown() {
      return eventShown;
    },
    get sackReport() {
      return sackReport;
    },
    closeSackReport: () => (sacks = sacks.slice(1)),
    get discoveryReport() {
      return discoveryReport;
    },
    closeDiscoveryReport,
    showEvent: (shown: boolean) => {
      eventsAside = !shown;
      eventOutcome = null;
    },
    answerEvent: async (option: string) => {
      const event = events.at(0);
      const chosen = event?.options.find(({ id }) => id === option);
      if (resolving || !event || !chosen) {
        return;
      }
      await order({ type: "answerEvent", event: event.number, option }, () => {
        if (world && leavesToChance(chosen.does)) {
          // named before the world moves on: a division that is gone has no name any more
          const { icon, title, about, tile } = event;
          eventOutcome = { icon, title, about, tile, chosen: chosen.text, came: consequencesOf(world, event, came) };
        }
      });
    },
    get soughtTechnology() {
      return soughtTechnology;
    },
    get deal() {
      return deal;
    },
    get alerts() {
      return alerts;
    },
    get selected() {
      // a delta patches the world in place, so the projection's fresh `meta` is what says the unit
      // may have moved since this was last read
      if (selectedUnit === null || !world || !meta) {
        return null;
      }
      const unit = world.units.get(selectedUnit);
      const replacement = replacementOf(meta, currentOrders?.replacement);
      return unit
        ? {
            id: unit.id,
            tile: unit.tile,
            unit,
            supply: unitSupplyOf(world, unit),
            pay: unitPayOf(meta, unit, currentOrders?.returned ?? {}),
            combat: combatFor(meta.combat, unit),
            spent: !canStillAct(world, unit),
            replacement,
            experience: experienceOf(meta.tiers, unit, replacement),
            skipped: skipped.has(unit.id),
          }
        : null;
    },
    get hasNextUnit() {
      // read `meta` for the same reason as `selected`
      return meta !== null && actionable(selectedUnit).some((unit) => unit.id !== selectedUnit);
    },
    get lens() {
      return lens;
    },
    get knownNations() {
      // read `meta` for the same reason as `selected`: a delta changes the borders in place
      if (!world || !meta) {
        return [];
      }
      return knownNations(world, viewer);
    },
    get reach() {
      // the pointer gives the unit no orders while it draws a road
      return roadTool.on ? null : reach;
    },
    get previewPath() {
      if (roadTool.on || hoveredIndex === null || !reach || selectedUnit === null) {
        return null;
      }
      const path = pathTo(reach, hoveredIndex);
      return path && path.length > 0 ? path : null;
    },
    get targets() {
      return targets;
    },
    get pointedAttack() {
      return pointedAttack;
    },
    get prizes() {
      return prizes;
    },
    get pointedPrize() {
      return pointedPrize;
    },
    get pointedLair() {
      return pointedLair;
    },
    get attack() {
      return attack;
    },
    get raidRoutes() {
      return raidRoutes;
    },
    get notes() {
      return notes;
    },
    get focusTile() {
      return focusTile;
    },
    get inspected() {
      return inspected;
    },
    get inspectedLair() {
      return inspectedLair;
    },
    get settlement() {
      return settlement;
    },
    get inHand() {
      return inHand;
    },
    get settlementPage() {
      return settlementPage;
    },
    get phase() {
      return phase;
    },
    get percent() {
      return percent;
    },
    get slowTurn() {
      return slowTurn;
    },
    get over() {
      return meta?.outcome != null;
    },
    get ending() {
      return ending;
    },
    get endingShown() {
      return ending !== null && !endingSeen;
    },
    showEnding: (shown: boolean) => (endingSeen = !shown),
    get starting() {
      return starting;
    },
    get error() {
      return error;
    },
    get log() {
      return log;
    },

    get camera() {
      return camera;
    },
    placeCamera: (place: CameraPlace) => (camera = place),

    open,
    start,
    startNewGame: async () => {
      if (!resolving) {
        await startNewGame();
      }
    },

    endTurn: async () => {
      if (!meta || resolving) {
        return;
      }
      resolving = true;
      const slow = setTimeout(() => (slowTurn = true), SLOW_TURN);
      error = null;
      // what ran dry last turn has had its turn on the map
      const exhausted = [...justExhausted];
      justExhausted.clear();
      try {
        const outcome = await session.endTurn();
        if (outcome.type === "refused") {
          // still the same turn
          exhausted.forEach((deposit) => justExhausted.add(deposit));
          record([{ kind: "turnRefused", refusal: outcome.refusal }]);
          if (outcome.refusal.kind === "gridShort") {
            gridOpen = true;
            over = null;
          } else if (outcome.refusal.kind === "eventsWaiting") {
            eventsAside = false;
            over = null;
          }
          return;
        }
        // whatever kept the turn from ending is settled
        gridOpen = false;
        eventsAside = false;
        eventOutcome = null;
        // a new turn: everyone can act again, the skipped included
        skipped.clear();
        // the version the client last drew: everything since is what it has to catch up with
        await catchUp(meta.version);
        if (outcome.type === "cancelled") {
          record([{ kind: "turnCancelled" }]);
        }
      } catch (turnError) {
        fail(turnError);
      } finally {
        clearTimeout(slow);
        resolving = false;
        slowTurn = false;
        phase = null;
        percent = 0;
      }
    },

    cancelTurn: () => session.cancelTurn(),

    selectOrInspect: async (tile: OffsetCoords, shift = false) => {
      if (!world) {
        return;
      }
      const index = tile.row * world.columns + tile.col;
      if (roadTool.on) {
        roadTool.pick(index, shift);
        return;
      }
      const own = [...world.units.values()].find((unit) => unit.tile === index && unit.owner === viewer);
      if (own && !resolving && own.id !== selectedUnit) {
        // selecting a unit replaces the tile inspected before it: its own is a second click away, but in the
        // dock, which has room for both
        inspectedTile = null;
        if (settlement?.ring.some(({ details }) => details.index === index)) {
          takeInHand(index);
        }
        select(own.id);
        await refreshOrders();
        return;
      }
      const target = targetOn(world, currentOrders, index);
      if (target !== null && target !== attacked) {
        // likewise for an enemy within reach: its tile is a second click away
        inspectedTile = null;
        attacked = target;
        return;
      }
      showTile(index);
      // A deliberate map pick reopens Districts even when the tile was already in hand.
      // Panel navigation via showTile keeps the current page in that case.
      if (settlement && inspectedTile === null) settlementPage = "districts";
    },

    orderBuild: async (tile: number, template: string) => {
      if (world && !resolving) {
        const type = outpostTemplateOf(world.meta, template) ? "buildOutpost" : "constructBuilding";
        await order({ type, template, tile: tileDetailsOf(world, tile).coords });
      }
    },

    orderDistrict: async (tile: number) => {
      if (!world || resolving) {
        return;
      }
      const { coords, districtOffer } = tileDetailsOf(world, tile);
      if (districtOffer) {
        await order({ type: "layOutDistrict", settlement: districtOffer.settlement, tile: coords });
      }
    },

    orderUpgrade: async (tile: number) => {
      if (!world || resolving) {
        return;
      }
      const building = tileDetailsOf(world, tile).building;
      if (building) {
        await order({ type: "upgradeBuilding", building: building.id });
      }
    },

    orderDemolish: async (tile: number) => {
      if (!world || resolving) {
        return;
      }
      const building = tileDetailsOf(world, tile).building;
      if (building) {
        await order({ type: "demolishBuilding", building: building.id });
      }
    },

    orderRaise: async (id: number) => {
      if (!resolving) {
        await order({ type: "upgradeSettlement", settlement: id });
      }
    },

    orderDivision: async (id: number, template: string) => {
      if (!resolving) {
        await order({ type: "raiseUnit", settlement: id, template });
      }
    },

    orderDisband: async () => {
      if (!resolving && selectedUnit !== null) {
        // another unit may take its ID
        const unit = selectedUnit;
        await order({ type: "disbandUnit", unit }, () => {
          skipped.delete(unit);
          if (selectedUnit === unit) {
            select(null);
          }
        });
      }
    },

    toggleRoadTool: () => {
      if (roadTool.on) {
        roadTool.close();
      } else if (roadsOf(meta)) {
        inspectedTile = null;
        roadTool.open();
      }
    },
    dropRoad: roadTool.drop,
    orderRoad: async () => {
      const { plan, ready } = roadTool;
      if (!world || resolving || !plan || !ready) {
        return;
      }
      const { columns } = world;
      const path = plan.path.map((tile) => ({ col: tile % columns, row: Math.floor(tile / columns) }));
      // the tool stays out, for the next road
      await order({ type: "layRoad", path }, roadTool.drop);
    },

    orderSwitch: async (buildings: readonly number[], on: boolean) => {
      if (!resolving && buildings.length > 0) {
        await order({ type: "switchBuildings", buildings: [...buildings], on });
      }
    },

    orderAttack: async () => {
      if (attack) {
        await fight(attack.target.id);
      }
    },

    orderReplacement: async () => {
      if (!resolving && selectedUnit !== null) {
        await order({ type: "replaceCompany", unit: selectedUnit });
      }
    },

    orderTo: async (tile: OffsetCoords) => {
      if (!world || !meta || resolving || selectedUnit === null || roadTool.on) {
        return;
      }
      const index = tile.row * world.columns + tile.col;
      const target = targetOn(world, currentOrders, index);
      if (target !== null) {
        await fight(target);
        return;
      }
      // the path the simulation itself offered, when it offered one; a tile it did not (never
      // explored, say) still gets the single step it always got, and the simulation's verdict on
      // it. No rule is checked here either way.
      const columns = world.columns;
      const steps = reach ? pathTo(reach, index) : null;
      const path =
        steps && steps.length > 0
          ? steps.map((step) => ({ col: step % columns, row: Math.floor(step / columns) }))
          : [{ col: tile.col, row: tile.row }];
      await order({ type: "moveUnit", unit: selectedUnit, path }, () => (attacked = null));
    },

    showTile,
    showSettlementPage: (page: SettlementPage) => (settlementPage = page),
    openSettlement: (id: number, tile?: number, page: SettlementPage = "districts") => {
      const seat = world?.settlements.get(id)?.tile;
      if (seat === undefined) {
        return;
      }
      openId = id;
      handTile = tile ?? seat;
      settlementPage = page;
      // the dock shows it now
      inspectedTile = null;
    },
    closeSettlement: () => (openId = null),
    putAway: (alert: string) => {
      if (meta) {
        putAway = withPutAway(putAway, meta.alerts, alert);
      }
    },
    toggleGrid: () => {
      // open behind what is over the map, it could not be seen
      gridOpen = over !== null || eventShown || !gridOpen;
      over = null;
      eventsAside = true;
    },
    closeGrid: () => (gridOpen = false),
    toggleMarket: () => (over = over === "market" || !market ? null : "market"),
    closeMarket: () => (over = null),
    toggleResearch: () => {
      closeDiscoveryReport();
      over = over === "research" || !research ? null : "research";
      soughtTechnology = null;
    },
    seekTechnology: (technology: string) => {
      closeDiscoveryReport();
      over = research && "research";
      soughtTechnology = technology;
    },
    closeResearch: () => (over = null),
    orderResearch: async (queue: readonly string[]) => {
      if (!resolving) {
        await order({ type: "research", queue });
      }
    },
    putInDeal: (resource: StoredResource, lots: number) => {
      const good = market?.goods.find((traded) => traded.resource === resource);
      if (good) {
        madeUp = withLots(deal, resource, boundedLots(good, stocksOf(meta, viewer)[resource].quantity, lots));
      }
    },
    makeDeal: async () => {
      if (!resolving && Object.keys(deal).length > 0) {
        await order({ type: "trade", lots: deal }, () => (madeUp = {}));
      }
    },
    orderTrade: async (lots: Deal) => {
      if (!resolving) {
        await order({ type: "trade", lots });
      }
    },
    closeInspection: () => (inspectedTile = null),
    selectUnit: async (unit: number) => {
      if (!resolving && world?.units.get(unit)?.owner === viewer) {
        inspectedTile = null;
        select(unit);
        await refreshOrders();
      }
    },
    deselectUnit: () => select(null),
    closeAttack: () => (attacked = null),
    escape: () => {
      if (ending && !endingSeen) {
        endingSeen = true;
      } else if (over) {
        over = null;
      } else if (sackReport) {
        sacks = sacks.slice(1);
      } else if (discoveryReport) {
        closeDiscoveryReport();
      } else if (eventShown) {
        // an outcome was seen: the next event shows, if there is one
        eventsAside = eventOutcome === null;
        eventOutcome = null;
      } else if (gridOpen) {
        gridOpen = false;
      } else if (roadTool.on) {
        roadTool.back();
      } else if (inspectedTile !== null) {
        inspectedTile = null;
      } else if (attack) {
        attacked = null;
      } else if (settlement) {
        openId = null;
      } else if (selectedUnit !== null) {
        select(null);
      } else {
        lens = NO_LENS;
      }
    },

    previewSupply: async (tile: number, range: number | null) => {
      forgetPreview();
      // resolving, the answer would wait for the turn to end
      if (range === null || !world || resolving) {
        return;
      }
      const request = previewRequest;
      const tiles = await session.supplyBrought(viewer, tile, range);
      if (request === previewRequest) {
        supplyPreview = { tile, tiles };
      }
    },

    toggleLens: (kind: LensKind) => {
      lens = lensToggled(lens, kind);
    },
    filterResources: (filter: ResourceFilter) => {
      lens = lensFiltered(lens, filter);
    },

    hoverTile: (tile: OffsetCoords | null) => {
      hoveredIndex = tile && world ? tile.row * world.columns + tile.col : null;
      roadTool.hover(hoveredIndex);
    },

    skipUnit: () => {
      if (selectedUnit === null) {
        return;
      }
      skipped.add(selectedUnit);
      const [next] = actionable(selectedUnit);
      if (next) {
        selectNext();
      } else {
        select(null);
      }
    },

    nextUnit: selectNext,

    get wholeMap() {
      return wholeMap;
    },
    toggleWholeMap: async () => {
      wholeMap = !wholeMap;
      if (!world) {
        // the game being started opens with it
        return;
      }
      try {
        const projection = await session.snapshot(viewer, wholeMap);
        // another game may have been started since
        if (world) {
          apply(projection);
        }
      } catch (lost) {
        fail(lost);
      }
    },

    dispose: () => {
      unsubscribe();
      release();
    },
  };
};
