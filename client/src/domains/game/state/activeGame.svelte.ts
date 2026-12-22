import type { MapDeposit } from "../../map/deposits";
import type { MapConstruction } from "../../map/constructions";
import type { MapEntity } from "../../map/entities";
import type { HexMapData, OffsetCoords } from "../../map/hexMap";
import { isExplored } from "../../map/terrain";
import { SvelteSet } from "svelte/reactivity";

import { MAX_SEED } from "../../map/procgen/planetGenerator";
import type { ResourceStock, StoredResource } from "../resources";
import { DEFAULT_SCRIPTS } from "../scripts";
import { type GameSessionHandle, createGameSession } from "../session/gameSession";
import type {
  CommandRejection,
  GameCommand,
  GameEvent,
  GridMeta,
  NationMeta,
  NewGameSettings,
  ProjectionMeta,
  ReachableData,
  TurnPhase,
  TurnRefusal,
  WorldProjection,
} from "../session/protocol";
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
import { type SlotFigures, type SlotView, type TileDetails, slotFiguresOf, slotOf, tileDetailsOf } from "./tileDetails";
import { stocksOf } from "./stocks";
import { type UnitView, type WorldState, applyProjection, toHexMapData } from "./worldState";

/** How many entries of the turn log are kept. */
const LOG_LENGTH = 40;

/** The map a new game starts on. TODO: until there is a new-game screen to choose it. */
const DEFAULT_MAP = { columns: 60, rows: 40, nations: 3 };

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
  | { kind: "turnCancelled" };

/** The viewer's unit the player is giving orders to, with what the panel shows of it. */
export type SelectedUnit = {
  id: number;
  tile: number;
  unit: UnitView;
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
  /** The deposits the map draws on the ground, rebuilt on every projection for the same reason. */
  readonly deposits: readonly MapDeposit[];
  /** The nation being played, whose eyes everything is seen through. */
  readonly viewer: number;
  readonly turn: number;
  /** The viewer's own stockpiles, every resource present even when it holds none. */
  readonly stocks: Record<StoredResource, ResourceStock>;
  /** The viewer's own electricity, which no stockpile holds. */
  readonly grid: GridMeta;
  /** The viewer's buildings that make or draw it, for the grid panel. */
  readonly gridBuildings: readonly GridBuilding[];
  /** Whether the grid panel is open: the player's doing, or a turn's that cannot end without it. */
  readonly gridOpen: boolean;
  toggleGrid: () => void;
  closeGrid: () => void;
  readonly selected: SelectedUnit | null;
  /**
   * Where the selected unit can get to this turn, as the simulation answered, or `null` while
   * nothing is selected or the answer has not come back. Drawn over the map, never decided here.
   */
  readonly reach: ReachableData | null;
  /** The steps to the hovered tile when it is in reach, for the map to preview; `null` otherwise. */
  readonly previewPath: readonly number[] | null;
  /** A tile worth framing the camera on, such as the viewer's unit when a new game starts. */
  readonly focusTile: number | null;
  readonly phase: TurnPhase | null;
  readonly percent: number;
  readonly resolving: boolean;
  readonly starting: boolean;
  readonly error: string | null;
  readonly log: readonly GameLogEntry[];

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
   * What a left click does: select one of the viewer's units on the tile, or inspect the tile. With
   * the focus view open, the focus follows the click.
   */
  selectOrInspect: (tile: OffsetCoords) => Promise<void>;
  /** What a right click does: order the selected unit onto the tile. Nothing without one selected. */
  orderMove: (tile: OffsetCoords) => Promise<void>;
  /** The tile the tile panels describe, `null` when none is inspected. */
  readonly inspected: TileDetails | null;
  /** Its building slot, as the panels draw it. */
  readonly inspectedSlot: SlotView | null;
  /** What that slot's actions cost and give. */
  readonly inspectedFigures: SlotFigures | null;
  /** Order a building of `template` on the inspected tile. A refusal lands in the turn log. */
  orderBuild: (template: string) => Promise<void>;
  /** Order the next level of the inspected tile's building. A refusal lands in the turn log. */
  orderUpgrade: () => Promise<void>;
  /** Have the settlement next to the inspected tile lay a district out on it. A refusal lands in the turn log. */
  orderDistrict: () => Promise<void>;
  /** Switch buildings of the viewer's on or off, all at once. A refusal lands in the turn log. */
  orderSwitch: (buildings: readonly number[], on: boolean) => Promise<void>;
  /** Whether the inspected tile is shown in the docked focus view rather than the compact panel. */
  readonly focusOpen: boolean;
  /** Show the inspected tile in the focus view. Nothing for a tile never explored. */
  openFocus: () => void;
  /** Inspect a tile, by its index, in the focus view straight away. */
  openFocusOn: (tile: number) => void;
  /** Back to the compact panel. */
  closeFocus: () => void;
  /** Stop inspecting: both panels close. */
  closeInspection: () => void;
  deselectUnit: () => void;
  /**
   * What Escape does: close the grid panel, else the focus view, else the compact panel, else deselect the unit,
   * else the lens.
   */
  escape: () => void;
  /** The tile under the pointer, `null` once it leaves the map: what the path preview follows. */
  hoverTile: (tile: OffsetCoords | null) => void;
  /** Set the selected unit aside for this turn and go to the next one that can still act. */
  skipUnit: () => void;
  /**
   * Select the next of the viewer's units that still has points and was not skipped, after the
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
  /** Release the session worker. */
  dispose: () => void;
};

const randomSeed = () => Math.floor(Math.random() * (MAX_SEED + 1));

export const createActiveGame = (): ActiveGame => {
  const session: GameSessionHandle = createGameSession();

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
  let viewer = $state(0);

  let phase = $state<TurnPhase | null>(null);
  let percent = $state(0);
  let resolving = $state(false);
  let starting = $state(false);
  let error = $state<string | null>(null);
  let log = $state<GameLogEntry[]>([]);
  let selectedUnit = $state<number | null>(null);
  let inspectedTile = $state<number | null>(null);
  let focusOpen = $state(false);
  let gridOpen = $state(false);
  let focusTile = $state<number | null>(null);
  let reach = $state.raw<ReachableData | null>(null);
  let hoveredIndex = $state<number | null>(null);
  let lens = $state.raw<Lens>(NO_LENS);
  /** Units set aside by the player this turn. Cleared when the turn ends, like their points refill. */
  const skipped = new SvelteSet<number>();
  /**
   * The viewer's deposits that ran dry in the turn last resolved, as its events told: the map shows
   * them going for that one turn. Forgotten when the next turn is ended.
   */
  const justExhausted = new SvelteSet<number>();
  /** The latest reachability request: an older answer arriving late must not overwrite a newer one. */
  let reachRequest = 0;

  const record = (entries: GameLogEntry[]) => {
    if (entries.length > 0) {
      log = [...log, ...entries].slice(-LOG_LENGTH);
    }
  };

  const fail = (thrown: unknown) => {
    error = thrown instanceof Error ? thrown.message : String(thrown);
  };

  /**
   * The viewer's units with something left to do this turn, in the simulation's order, starting
   * after `after` and wrapping around. The simulation says who can move; the player says who waits.
   */
  const actionable = (after: number | null): UnitView[] => {
    if (!world) {
      return [];
    }
    const own = [...world.units.values()].filter(
      (unit) => unit.owner === viewer && unit.movementLeft > 0 && !skipped.has(unit.id),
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
    selectedUnit = next.id;
    focusTile = next.tile;
    void refreshReach();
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
      // the viewer's own unit: at turn 1 it is the only thing there is to look at
      const own = [...applied.state.units.values()].find(({ owner }) => owner === viewer);
      focusTile = own?.tile ?? null;
    }
    world = applied.state;
    // a new object on every projection, unlike the world it belongs to
    meta = applied.state.meta;
    dirtyTiles = applied.dirtyTiles;
    // settlements are sparse: rebuilding the list costs less than tracking which ones moved
    entities = mapEntitiesOf(applied.state);
    constructions = constructionsOf(applied.state);
    deposits = mapDepositsOf(applied.state, justExhausted);
  };

  /**
   * Ask the simulation where the selected unit can get to. Asked again after every order and every
   * projection applied, since both can move the answer.
   */
  const refreshReach = async () => {
    const request = ++reachRequest;
    const unit = selectedUnit;
    if (unit === null || !world) {
      reach = null;
      return;
    }
    const answer = await session.reachable(viewer, unit);
    if (request === reachRequest) {
      reach = answer;
    }
  };

  /** Catch up with everything that changed since the projection currently drawn. */
  const catchUp = async (since: number) => {
    apply(await session.project(viewer, since));
    await refreshReach();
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
          }
        }
        break;
      case "error":
        error = notification.message;
        break;
    }
  });

  /** Give an order, and catch up with what it changed - or tell the turn log why it was refused. */
  const order = async (command: GameCommand) => {
    const rejection = await session.submit(command);
    if (rejection) {
      record([{ kind: "rejected", rejection }]);
      return;
    }
    if (meta) {
      await catchUp(meta.version);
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
    selectedUnit = null;
    reach = null;
    hoveredIndex = null;
    skipped.clear();
    justExhausted.clear();
    focusTile = null;
    inspectedTile = null;
    focusOpen = false;
    gridOpen = false;
    lens = NO_LENS;
    try {
      const ready = await session.start(settings);
      viewer = ready.localPlayer;
      apply(await session.snapshot(ready.localPlayer));
    } catch (startError) {
      fail(startError);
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
    get deposits() {
      return deposits;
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
    get gridBuildings() {
      // read `meta` for the same reason as `selected`, below
      return world && meta ? gridBuildingsOf(world) : [];
    },
    get gridOpen() {
      return gridOpen;
    },
    get selected() {
      // a delta patches the world in place, so the projection's fresh `meta` is what says the unit
      // may have moved since this was last read
      if (selectedUnit === null || !world || !meta) {
        return null;
      }
      const unit = world.units.get(selectedUnit);
      return unit ? { id: unit.id, tile: unit.tile, unit, skipped: skipped.has(unit.id) } : null;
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
      return reach;
    },
    get previewPath() {
      if (hoveredIndex === null || !reach || selectedUnit === null) {
        return null;
      }
      const path = pathTo(reach, hoveredIndex);
      return path && path.length > 0 ? path : null;
    },
    get focusTile() {
      return focusTile;
    },
    get inspected() {
      // read `meta` for the same reason as `selected`: a delta may have changed the tile in place
      if (inspectedTile === null || !world || !meta) {
        return null;
      }
      return tileDetailsOf(world, inspectedTile);
    },
    get inspectedSlot() {
      if (inspectedTile === null || !world || !meta) {
        return null;
      }
      return slotOf(tileDetailsOf(world, inspectedTile), viewer);
    },
    get inspectedFigures() {
      if (inspectedTile === null || !world || !meta) {
        return null;
      }
      const details = tileDetailsOf(world, inspectedTile);
      return slotFiguresOf(world, details, slotOf(details, viewer));
    },
    get focusOpen() {
      return focusOpen;
    },
    get phase() {
      return phase;
    },
    get percent() {
      return percent;
    },
    get resolving() {
      return resolving;
    },
    get starting() {
      return starting;
    },
    get error() {
      return error;
    },
    get log() {
      return log;
    },

    start,
    startNewGame: () => start({ seed: randomSeed(), ...DEFAULT_MAP, scripts: DEFAULT_SCRIPTS }),

    endTurn: async () => {
      if (!meta || resolving) {
        return;
      }
      resolving = true;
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
          gridOpen = true;
          return;
        }
        // whatever kept the turn from ending is settled
        gridOpen = false;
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
        resolving = false;
        phase = null;
        percent = 0;
      }
    },

    cancelTurn: () => session.cancelTurn(),

    selectOrInspect: async (tile: OffsetCoords) => {
      if (!world) {
        return;
      }
      const index = tile.row * world.columns + tile.col;
      // the focus view only ever shows a tile something is known of: a click into the dark leaves it be
      if (focusOpen && !isExplored(world.terrain[index])) {
        return;
      }
      const own = [...world.units.values()].find((unit) => unit.tile === index && unit.owner === viewer);
      // with the focus view open, the focus follows every click; otherwise selecting a unit replaces
      // the tile panel with the unit's
      inspectedTile = own && !focusOpen ? null : index;
      if (own && !resolving) {
        selectedUnit = own.id;
        await refreshReach();
      }
    },

    orderBuild: async (template: string) => {
      if (!world || !meta || resolving || inspectedTile === null) {
        return;
      }
      await order({ type: "constructBuilding", template, tile: tileDetailsOf(world, inspectedTile).coords });
    },

    orderDistrict: async () => {
      if (!world || !meta || resolving || inspectedTile === null) {
        return;
      }
      const { coords, districtOffer } = tileDetailsOf(world, inspectedTile);
      if (districtOffer) {
        await order({ type: "layOutDistrict", settlement: districtOffer.settlement, tile: coords });
      }
    },

    orderUpgrade: async () => {
      if (!world || !meta || resolving || inspectedTile === null) {
        return;
      }
      const building = tileDetailsOf(world, inspectedTile).building;
      if (building) {
        await order({ type: "upgradeBuilding", building: building.id });
      }
    },

    orderSwitch: async (buildings: readonly number[], on: boolean) => {
      if (!resolving && buildings.length > 0) {
        await order({ type: "switchBuildings", buildings: [...buildings], on });
      }
    },

    orderMove: async (tile: OffsetCoords) => {
      if (!world || !meta || resolving || selectedUnit === null) {
        return;
      }
      const index = tile.row * world.columns + tile.col;
      // the path the simulation itself offered, when it offered one; a tile it did not (never
      // explored, say) still gets the single step it always got, and the simulation's verdict on
      // it. No rule is checked here either way.
      const columns = world.columns;
      const steps = reach ? pathTo(reach, index) : null;
      const path =
        steps && steps.length > 0
          ? steps.map((step) => ({ col: step % columns, row: Math.floor(step / columns) }))
          : [{ col: tile.col, row: tile.row }];
      await order({ type: "moveUnit", unit: selectedUnit, path });
    },

    openFocus: () => {
      if (world && inspectedTile !== null && isExplored(world.terrain[inspectedTile])) {
        focusOpen = true;
      }
    },
    openFocusOn: (tile: number) => {
      if (world && isExplored(world.terrain[tile])) {
        inspectedTile = tile;
        focusOpen = true;
      }
    },
    toggleGrid: () => (gridOpen = !gridOpen),
    closeGrid: () => (gridOpen = false),
    closeFocus: () => (focusOpen = false),
    closeInspection: () => {
      inspectedTile = null;
      focusOpen = false;
    },
    deselectUnit: () => {
      selectedUnit = null;
      reach = null;
    },
    escape: () => {
      if (gridOpen) {
        gridOpen = false;
      } else if (focusOpen) {
        focusOpen = false;
      } else if (inspectedTile !== null) {
        inspectedTile = null;
      } else if (selectedUnit !== null) {
        selectedUnit = null;
        reach = null;
      } else {
        lens = NO_LENS;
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
        selectedUnit = null;
        reach = null;
      }
    },

    nextUnit: selectNext,

    dispose: () => {
      unsubscribe();
      session.dispose();
    },
  };
};
