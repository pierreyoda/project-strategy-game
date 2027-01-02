import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { GameSessionHandle, GameSessionListener } from "../session/gameSession";
import {
  type AlertMeta,
  type CommandRejection,
  type Consequence,
  type GameCommand,
  type GameEvent,
  type ProjectionMeta,
  RoadGround,
  type RoadRoute,
  type SettlementMeta,
  type TurnRefusal,
  type UnitOrders,
  type WaitingEvent,
  type WorldSnapshotData,
} from "../session/protocol";
import { type ActiveGame, SLOW_TURN, createActiveGame } from "./activeGame.svelte";
import {
  NO_OUTPOSTS,
  RIVAL,
  type TestTile,
  VIEWER,
  holdingsOf,
  marketWith,
  researchOfNone,
  snapshotOf,
} from "./testWorld";

/** The world the session answers with, in place of a simulation in a worker. */
let snapshot: WorldSnapshotData;
/** The orders it was given. */
const submitted: GameCommand[] = [];
let supplyBrought: (tile: number, range: number) => Promise<Uint32Array>;
/** What the turn being ended waits for. */
let turnResolved: Promise<void> = Promise.resolve();
/** Why it does not begin one, `null` while it does. */
let turnRefusal: TurnRefusal | null = null;
/** Why it refuses the orders, `null` while it does not. */
let rejection: CommandRejection | null = null;
/** What each unit can be ordered besides going somewhere. */
let unitOrders: (unit: number) => UnitOrders | null = () => null;
/** Whether each projection it was asked for was of the whole map. */
const wholeMaps: boolean[] = [];
/** Told what happens in the session. */
let listener: GameSessionListener = () => {};

vi.mock("../session/gameSession", () => ({
  createGameSession: (): GameSessionHandle => ({
    start: () => Promise.resolve({ localPlayer: VIEWER, turn: 1, version: 1 }),
    submit: (command) => {
      submitted.push(command);
      return Promise.resolve(rejection);
    },
    endTurn: () =>
      turnResolved.then(() =>
        turnRefusal ? { type: "refused", refusal: turnRefusal } : { type: "complete", turn: 2, version: 2 },
      ),
    cancelTurn: () => {},
    snapshot: (_viewer, wholeMap) => {
      wholeMaps.push(wholeMap);
      return Promise.resolve({ kind: "full", snapshot });
    },
    project: (_viewer, _since, wholeMap) => {
      wholeMaps.push(wholeMap);
      return Promise.resolve({ kind: "full", snapshot });
    },
    reachable: () => Promise.resolve(null),
    unitOrders: (_viewer, unit) => Promise.resolve(unitOrders(unit)),
    supplyBrought: (_viewer, tile, range) => supplyBrought(tile, range),
    roadGround: () => Promise.resolve(new Uint8Array(COLUMNS).fill(RoadGround.Start)),
    roadRoute: (_viewer, stops) => Promise.resolve(straightTo(stops)),
    subscribe: (told) => {
      listener = told;
      return () => {};
    },
    dispose: () => {},
  }),
}));

const COLUMNS = 8;
/** The way through some tiles, as if nothing were between them. */
const straightTo = (stops: readonly number[]): RoadRoute => ({
  kind: "plan",
  path: [...stops],
  tiles: stops.length - 1,
  cost: { credits: 20 },
  turns: 1,
  walkBefore: 2,
  walkAfter: 1,
});
/** A row of the viewer's land: the capital with a unit on it, and another unit two tiles away. */
const CAPITAL = 0;
/** Of the capital's ring: the map wraps around. */
const NEXT = 1;
const ACROSS_SEAM = COLUMNS - 1;
const SECOND_UNIT = 2;
const PLAIN = 5;
const ROW: TestTile[] = Array.from({ length: COLUMNS }, (_, index) => ({
  owner: VIEWER,
  settlement: index === CAPITAL,
  unit: index === CAPITAL || index === SECOND_UNIT,
}));
const LANDFALL: SettlementMeta = {
  id: CAPITAL,
  name: "Landfall",
  holdings: holdingsOf(),
};

describe("what a click and Escape do", () => {
  let game: ActiveGame;
  const click = (index: number) => game.selectOrInspect({ col: index % COLUMNS, row: Math.floor(index / COLUMNS) });

  beforeEach(async () => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL] }, ROW);
    supplyBrought = () => Promise.resolve(new Uint32Array());
    submitted.length = 0;
    game = createActiveGame();
    await game.startNewGame();
  });

  it("selects the unit on a tile first, and shows its tile on a second click", async () => {
    await click(CAPITAL);
    expect(game.selected?.tile).toBe(CAPITAL);
    expect(game.inspected).toBeNull();

    await click(CAPITAL);
    expect(game.selected?.tile, "still selected").toBe(CAPITAL);
    expect(game.inspected?.details.index).toBe(CAPITAL);
  });

  it("shows any other tile straight away, the unit staying selected", async () => {
    await click(CAPITAL);
    await click(PLAIN);
    expect(game.selected?.tile).toBe(CAPITAL);
    expect(game.inspected?.details.index).toBe(PLAIN);

    await click(SECOND_UNIT);
    expect(game.selected?.tile).toBe(SECOND_UNIT);
    expect(game.inspected, "another unit takes the tile's place").toBeNull();
  });

  it("closes the last thing opened on Escape: the grid panel, the tile, the unit, the lens", async () => {
    game.toggleLens("political");
    await click(CAPITAL);
    await click(PLAIN);
    game.toggleGrid();

    game.escape();
    expect([game.gridOpen, game.inspected?.details.index]).toStrictEqual([false, PLAIN]);
    game.escape();
    expect([game.inspected, game.selected?.tile]).toStrictEqual([null, CAPITAL]);
    game.escape();
    expect([game.selected, game.lens.kind]).toStrictEqual([null, "political"]);
    game.escape();
    expect(game.lens.kind).toBe("none");
  });

  it("shows the tile a panel leads to", async () => {
    await click(CAPITAL);
    game.showTile(PLAIN);
    expect(game.inspected?.details.index).toBe(PLAIN);
  });

  describe("with a settlement open", () => {
    const shown = () => ({
      open: game.settlement?.name ?? null,
      inHand: game.inHand?.details.index ?? null,
      inspected: game.inspected?.details.index ?? null,
      selected: game.selected?.tile ?? null,
    });

    it("opens it on its own tile or on one of its ring, the bar making way", async () => {
      await click(NEXT);
      expect(shown()).toStrictEqual({ open: null, inHand: null, inspected: NEXT, selected: null });
      game.openSettlement(CAPITAL, NEXT);
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: NEXT, inspected: null, selected: null });
      game.openSettlement(CAPITAL);
      expect(shown()).toMatchObject({ inHand: CAPITAL });
      game.closeSettlement();
      expect(shown()).toStrictEqual({ open: null, inHand: null, inspected: null, selected: null });
    });

    it("takes a tile of its ring in hand, and leaves any other to the bar beside it", async () => {
      game.openSettlement(CAPITAL);
      await click(ACROSS_SEAM);
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: ACROSS_SEAM, inspected: null, selected: null });
      await click(PLAIN);
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: ACROSS_SEAM, inspected: PLAIN, selected: null });
      await click(NEXT);
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: NEXT, inspected: null, selected: null });
    });

    it("returns to Districts when the player picks the current hex again on the map", async () => {
      game.openSettlement(CAPITAL, NEXT, "balance");
      await click(NEXT);
      expect(game.settlementPage).toBe("districts");
      expect(shown()).toMatchObject({ inHand: NEXT, inspected: null });
    });

    it("both selects a unit on its ring and takes the tile in hand", async () => {
      game.openSettlement(CAPITAL, NEXT);
      await click(CAPITAL);
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: CAPITAL, inspected: null, selected: CAPITAL });
      await click(SECOND_UNIT);
      expect(shown(), "not of the ring").toMatchObject({ inHand: CAPITAL, inspected: null, selected: SECOND_UNIT });
    });

    it("shows the tile a panel leads to in the dock when it is one of its own, in the bar when not", () => {
      game.openSettlement(CAPITAL);
      game.showTile(NEXT);
      expect(shown()).toMatchObject({ inHand: NEXT, inspected: null });
      game.showTile(PLAIN);
      expect(shown()).toMatchObject({ inHand: NEXT, inspected: PLAIN });
    });

    it("closes on Escape after the bar beside it, and before the unit", async () => {
      await click(CAPITAL);
      game.openSettlement(CAPITAL);
      await click(PLAIN);
      game.toggleGrid();

      game.escape();
      expect(game.gridOpen).toBe(false);
      game.escape();
      expect(shown()).toStrictEqual({ open: "Landfall", inHand: CAPITAL, inspected: null, selected: CAPITAL });
      game.escape();
      expect(shown()).toStrictEqual({ open: null, inHand: null, inspected: null, selected: CAPITAL });
      game.escape();
      expect(shown().selected).toBeNull();
    });

    it("opens on its districts or on the side asked for, and goes back to its districts with another tile", async () => {
      game.openSettlement(CAPITAL, undefined, "people");
      expect([game.settlementPage, shown().inHand]).toStrictEqual(["people", CAPITAL]);
      game.showTile(CAPITAL);
      expect(game.settlementPage, "the tile already in hand").toBe("people");
      await click(NEXT);
      expect(game.settlementPage).toBe("districts");

      game.showSettlementPage("balance");
      await click(PLAIN);
      expect(game.settlementPage, "the bar's tile, not the dock's").toBe("balance");
      game.closeSettlement();
      game.openSettlement(CAPITAL);
      expect(game.settlementPage).toBe("districts");
    });

    it("does not follow into another game", async () => {
      game.openSettlement(CAPITAL);
      await game.startNewGame();
      expect(shown()).toStrictEqual({ open: null, inHand: null, inspected: null, selected: null });
    });
  });
});

describe("the alerts", () => {
  let game: ActiveGame;
  const LOW: AlertMeta = {
    id: "alerts/default/alerts/electricity",
    level: "warning",
    icon: "electricity",
    title: "Electricity is low",
    figure: null,
    text: null,
    rows: [],
    opens: [{ type: "panel", panel: "electricity" }],
  };
  const NONE: AlertMeta = { ...LOW, level: "critical", title: "No more electricity" };
  /** The next projection raises `alerts`, its scripts saying `alertsLog`. */
  const raise = (alerts: AlertMeta[], alertsLog: string[] = []) => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL], alerts, alertsLog }, ROW);
  };
  const titles = () => game.alerts.map(({ title }) => title);
  const said = () => game.log.flatMap((entry) => (entry.kind === "alertsScript" ? [entry.message] : []));

  beforeEach(async () => {
    raise([LOW]);
    game = createActiveGame();
    await game.startNewGame();
  });

  it("follow every projection, put away or not", async () => {
    expect(titles()).toStrictEqual(["Electricity is low"]);
    game.putAway(LOW.id);
    expect(titles()).toStrictEqual([]);
    await game.endTurn();
    expect(titles(), "nothing new about it").toStrictEqual([]);

    raise([NONE]);
    await game.endTurn();
    expect(titles()).toStrictEqual(["No more electricity"]);
    game.putAway(NONE.id);
    expect(titles(), "not one that is going wrong").toStrictEqual(["No more electricity"]);
  });

  it("are all shown in another game", async () => {
    game.putAway(LOW.id);
    await game.startNewGame();
    expect(titles()).toStrictEqual(["Electricity is low"]);
  });

  it("have what their scripts say told once, for as long as they say the same", async () => {
    raise([], ["it failed"]);
    await game.endTurn();
    await game.endTurn();
    expect(said()).toStrictEqual(["it failed"]);
    raise([], ["it failed", "so did another"]);
    await game.endTurn();
    expect(said()).toStrictEqual(["it failed", "so did another"]);
    raise([]);
    await game.endTurn();
    raise([], ["it failed"]);
    await game.endTurn();
    expect(said()).toStrictEqual(["it failed", "so did another", "it failed"]);
  });
});

describe("ordering an outpost", () => {
  let game: ActiveGame;
  const EMPTY = 3;
  const OTHER = 4;

  beforeEach(async () => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL], outposts: NO_OUTPOSTS }, ROW);
    supplyBrought = (tile, range) => Promise.resolve(new Uint32Array([tile, range]));
    submitted.length = 0;
    game = createActiveGame();
    await game.startNewGame();
  });

  it("is told apart from a building by its template", async () => {
    await game.orderBuild(EMPTY, "node");
    await game.orderBuild(EMPTY, "mine");
    await game.orderBuild(EMPTY, "silo");
    expect(submitted.map(({ type }) => type)).toStrictEqual(["buildOutpost", "constructBuilding", "constructBuilding"]);
  });

  it("shows what a node would supply while it is considered, on the tile shown alone", async () => {
    game.showTile(EMPTY);
    await game.previewSupply(EMPTY, 5);
    expect(game.supplyPreview).toStrictEqual(new Uint32Array([EMPTY, 5]));

    game.showTile(OTHER);
    expect(game.supplyPreview, "another tile is shown").toBeNull();

    game.showTile(EMPTY);
    await game.previewSupply(EMPTY, 5);
    await game.previewSupply(EMPTY, null);
    expect(game.supplyPreview, "no longer pointed at").toBeNull();

    await game.previewSupply(EMPTY, 5);
    await game.orderBuild(EMPTY, "node");
    expect(game.supplyPreview, "ordered").toBeNull();
  });

  it("drops an answer that comes once it is no longer considered", async () => {
    let answer: (tiles: Uint32Array) => void = () => {};
    supplyBrought = () => new Promise((resolve) => (answer = resolve));
    game.showTile(EMPTY);
    const late = game.previewSupply(EMPTY, 5);
    await game.previewSupply(EMPTY, null);
    answer(new Uint32Array([1]));
    await late;
    expect(game.supplyPreview).toBeNull();
  });
});

describe("the divisions", () => {
  let game: ActiveGame;

  beforeEach(async () => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL] }, ROW);
    submitted.length = 0;
    game = createActiveGame();
    await game.startNewGame();
  });
  afterEach(() => (rejection = null));

  it("are raised by a settlement, by their template", async () => {
    await game.orderDivision(CAPITAL, "infantry");
    expect(submitted).toStrictEqual([{ type: "raiseUnit", settlement: CAPITAL, template: "infantry" }]);
  });

  it("are disbanded one at a time, the selected one, which no longer is", async () => {
    await game.orderDisband();
    expect(submitted, "none selected").toStrictEqual([]);

    await game.selectOrInspect({ col: CAPITAL, row: 0 });
    const unit = game.selected!.id;
    rejection = { kind: "notYourTurn", message: "" };
    await game.orderDisband();
    expect(game.selected?.id, "refused").toBe(unit);

    rejection = null;
    await game.orderDisband();
    expect(submitted.at(-1)).toStrictEqual({ type: "disbandUnit", unit });
    // the snapshot still has it, as it would another unit that took its ID
    expect(game.selected).toBeNull();
  });
});

describe("attacking", () => {
  let game: ActiveGame;
  /** An enemy next to the capital's unit, across the seam. */
  const ENEMY = ACROSS_SEAM;
  const click = (col: number) => game.selectOrInspect({ col, row: 0 });
  const forecast = {
    odds: 1,
    factors: [],
    attack: 16,
    defence: 10,
    attackerLoses: [],
    defenderLoses: [],
    destroyed: 0,
    fallsBack: 20,
    overruns: 0,
    worn: 0,
    cornered: false,
  };
  const [OWN, SECOND, RIVALS] = [0, 1, 2];

  beforeEach(async () => {
    const row = ROW.map((tile, index) => (index === ENEMY ? { owner: RIVAL, unit: true } : tile));
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL] }, row);
    unitOrders = (unit) => ({
      targets: unit === OWN ? [{ unit: RIVALS, forecast, refusal: null }] : [],
      prizes: [],
      replacement: { type: "refused", reason: "the unit is out of supply" },
      returned: { small_arms: 15 },
    });
    submitted.length = 0;
    game = createActiveGame();
    await game.startNewGame();
  });
  afterEach(() => {
    unitOrders = () => null;
    rejection = null;
  });

  it("marks the enemies the selected unit has within reach, and tells of the one pointed at", async () => {
    expect(game.targets).toStrictEqual([]);
    await click(CAPITAL);
    expect(game.targets).toStrictEqual([{ tile: ENEMY, odds: 1 }]);
    expect(game.selected).toMatchObject({
      replacement: { refusal: "the unit is out of supply" },
      pay: { returned: { small_arms: 15 } },
    });

    game.hoverTile({ col: ENEMY, row: 0 });
    expect(game.pointedAttack).toMatchObject({ attacker: { id: OWN }, target: { id: RIVALS }, forecast });
    game.hoverTile({ col: PLAIN, row: 0 });
    expect(game.pointedAttack).toBeNull();

    await click(SECOND_UNIT);
    expect([game.selected?.id, game.targets]).toStrictEqual([SECOND, []]);
  });

  it("opens the sheet on a click, and the enemy's tile on a second one", async () => {
    await click(ENEMY);
    expect([game.attack, game.inspected?.details.index], "no unit selected").toStrictEqual([null, ENEMY]);

    await click(CAPITAL);
    game.hoverTile({ col: ENEMY, row: 0 });
    await click(ENEMY);
    expect(game.attack?.target.id).toBe(RIVALS);
    expect(game.inspected).toBeNull();
    expect(game.pointedAttack, "the sheet says it all").toBeNull();

    await click(ENEMY);
    expect(game.inspected?.details.index).toBe(ENEMY);
    game.escape();
    expect([game.inspected, game.attack?.target.id]).toStrictEqual([null, RIVALS]);
    game.escape();
    expect([game.attack, game.selected?.id]).toStrictEqual([null, OWN]);
  });

  it("is ordered from the sheet, which closes, or by a right click", async () => {
    await click(CAPITAL);
    await click(ENEMY);
    rejection = { kind: "attackRefused", message: "" };
    await game.orderAttack();
    expect(game.attack, "refused").not.toBeNull();

    rejection = null;
    await game.orderAttack();
    expect(submitted.at(-1)).toStrictEqual({ type: "attackUnit", unit: OWN, target: RIVALS });
    expect(game.attack).toBeNull();

    submitted.length = 0;
    await game.orderTo({ col: ENEMY, row: 0 });
    await game.orderTo({ col: NEXT, row: 0 });
    expect(submitted.map(({ type }) => type)).toStrictEqual(["attackUnit", "moveUnit"]);
  });

  it("writes what the viewer's own attacks came to on the map", () => {
    const side = { lost: 1, suppressed: 0, destroyed: false };
    const [ours, theirs] = [
      { ...side, unit: OWN, nation: VIEWER, tile: CAPITAL },
      { ...side, unit: RIVALS, nation: RIVAL, tile: ENEMY },
    ];
    const fight = { type: "unitAttacked", odds: 1, fellBack: null, cornered: false, again: false } as const;
    listener({ type: "events", events: [{ ...fight, attacker: theirs, defender: ours }] });
    expect(game.notes, "an alert tells of a rival's").toStrictEqual([]);
    listener({ type: "events", events: [{ ...fight, attacker: ours, defender: theirs }] });
    expect(game.notes.map(({ words }) => words.map(({ tile }) => tile))).toStrictEqual([[CAPITAL, ENEMY]]);
  });

  it("leaves nobody selected when the unit falls", async () => {
    await click(SECOND_UNIT);
    const row = ROW.map((tile, index) => (index === SECOND_UNIT ? {} : tile));
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL] }, row);
    await game.endTurn();
    expect(game.selected).toBeNull();
  });

  it("selects the division an alert leads to, but no rival's", async () => {
    await game.selectUnit(SECOND);
    expect(game.selected?.tile).toBe(SECOND_UNIT);
    await game.selectUnit(RIVALS);
    expect(game.selected?.tile).toBe(SECOND_UNIT);
  });

  it("has a company of the selected unit's replaced", async () => {
    await game.orderReplacement();
    expect(submitted, "none selected").toStrictEqual([]);
    await click(CAPITAL);
    await game.orderReplacement();
    expect(submitted).toStrictEqual([{ type: "replaceCompany", unit: OWN }]);
  });
});

describe("taking settlements, and the end of the game", () => {
  let game: ActiveGame;
  const NORTHGATE = PLAIN;
  const withTown = (owner: number): TestTile[] =>
    ROW.map((tile, index) => (index === NORTHGATE ? { owner, settlement: true } : tile));
  const TOWNS: SettlementMeta[] = [LANDFALL, { id: 1, name: "Northgate", holdings: null }];
  const taken = { type: "settlementTaken", settlement: 1, tile: NORTHGATE, left: 360 } as const;
  const show = (settlements: SettlementMeta[], tiles: TestTile[], meta: Partial<ProjectionMeta> = {}) => {
    const shown = snapshotOf(COLUMNS, { settlements }, tiles);
    snapshot = { ...shown, meta: { ...shown.meta, ...meta } };
  };

  beforeEach(async () => {
    show(TOWNS, withTown(RIVAL));
    submitted.length = 0;
    game = createActiveGame();
    await game.startNewGame();
  });
  afterEach(() => {
    unitOrders = () => null;
    turnRefusal = null;
  });

  it("flags what the selected unit can take, and tells of the one pointed at", async () => {
    const aftermath = { leaving: 30, razed: false };
    unitOrders = () => ({
      targets: [],
      prizes: [{ tile: NORTHGATE, settlement: 1, outpost: null, lair: null, aftermath, refusal: null }],
      replacement: { type: "noneLost" },
      returned: {},
    });
    game.hoverTile({ col: NORTHGATE, row: 0 });
    expect([game.prizes, game.pointedPrize], "no unit selected").toStrictEqual([[], null]);
    await game.selectOrInspect({ col: CAPITAL, row: 0 });
    expect(game.prizes).toStrictEqual([NORTHGATE]);
    expect(game.pointedPrize).toMatchObject({ name: "Northgate", aftermath });
    game.hoverTile(null);
    expect(game.pointedPrize).toBeNull();
  });

  it("writes what the viewer takes on the map, once the land is theirs", async () => {
    listener({ type: "events", events: [{ ...taken, nation: VIEWER, from: RIVAL }] });
    expect(game.notes, "not yet").toStrictEqual([]);
    show(TOWNS, withTown(VIEWER));
    await game.endTurn();
    expect(game.notes).toHaveLength(1);
    expect(game.notes[0]).toMatchObject({ words: [{ tile: NORTHGATE }], glow: { tiles: [NORTHGATE] } });
    await game.endTurn();
    expect(game.notes, "written once").toHaveLength(1);
  });

  it("closes the dock of a settlement that is lost", async () => {
    game.openSettlement(CAPITAL);
    await game.endTurn();
    expect(game.settlement?.name, "still theirs").toBe("Landfall");
    show(
      [{ ...LANDFALL, holdings: null }],
      ROW.map((tile, index) => (index === CAPITAL ? { owner: RIVAL, settlement: true } : tile)),
    );
    await game.endTurn();
    expect(game.settlement).toBeNull();
    show([LANDFALL], ROW);
    await game.endTurn();
    expect(game.settlement, "nor does it open again once taken back").toBeNull();
  });

  it("shows how the game ended until it is put away, and again when asked", async () => {
    expect([game.over, game.ending, game.endingShown]).toStrictEqual([false, null, false]);
    game.openSettlement(CAPITAL);
    show([LANDFALL], ROW, { outcome: { winner: VIEWER, turn: 9 } });
    await game.endTurn();
    expect([game.over, game.endingShown]).toStrictEqual([true, true]);
    expect(game.ending).toMatchObject({ won: true, turn: 9 });

    game.escape();
    expect([game.endingShown, game.settlement?.name], "first of all").toStrictEqual([false, "Landfall"]);
    await game.endTurn();
    expect(game.endingShown, "put away for good").toBe(false);
    game.showEnding(true);
    expect(game.endingShown).toBe(true);

    show([LANDFALL], ROW);
    await game.startNewGame();
    expect([game.over, game.endingShown]).toStrictEqual([false, false]);
  });

  it("does not send the player to the grid when the turn cannot end for the game being over", async () => {
    turnRefusal = { kind: "gameOver", message: "the game is over" };
    await game.endTurn();
    expect(game.gridOpen).toBe(false);
  });
});

describe("the road tool", () => {
  const ROADS = { cost: { credits: 20 }, rough: 2, tilesPerTurn: 1, works: [] };
  let game: ActiveGame;
  const click = (index: number, shift = false) => game.selectOrInspect({ col: index, row: 0 }, shift);
  /** Let the simulation's answers in. */
  const answered = () => new Promise((resolve) => setTimeout(resolve));

  beforeEach(async () => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL], roads: ROADS }, ROW);
    rejection = null;
    submitted.length = 0;
    game = createActiveGame();
    await game.startNewGame();
  });

  it("takes the clicks while it is out, and the inspected tile's place", async () => {
    await click(PLAIN);
    game.toggleRoadTool();
    expect([game.roadTool?.on, game.inspected]).toStrictEqual([true, null]);
    await answered();
    await click(CAPITAL);
    expect([game.roadTool?.start, game.selected]).toStrictEqual([CAPITAL, null]);

    game.toggleRoadTool();
    await click(CAPITAL);
    expect([game.roadTool?.start, game.selected?.tile, game.roadSketch, game.roadDraft]).toStrictEqual([
      null,
      CAPITAL,
      null,
      null,
    ]);
  });

  it("orders the road shown, and stays out for the next", async () => {
    game.toggleRoadTool();
    await answered();
    await click(CAPITAL);
    await click(NEXT, true);
    await click(PLAIN);
    await answered();
    expect(game.roadDraft?.title).toBe("Landfall to tile 5, 0");
    await game.orderRoad();
    expect(submitted).toStrictEqual([
      { type: "layRoad", path: [CAPITAL, NEXT, PLAIN].map((col) => ({ col, row: 0 })) },
    ]);
    expect([game.roadTool?.on, game.roadTool?.start]).toStrictEqual([true, null]);
    await game.orderRoad();
    expect(submitted.length, "nothing left to order").toBe(1);
  });

  it("keeps a road that was refused, and says why", async () => {
    game.toggleRoadTool();
    await answered();
    await click(CAPITAL);
    await click(PLAIN);
    await answered();
    rejection = { kind: "illegalPlacement", message: "cannot build here: a road cannot cross mountains" };
    await game.orderRoad();
    expect(game.roadTool?.plan?.path).toStrictEqual([CAPITAL, PLAIN]);
    expect(game.log.at(-1)).toStrictEqual({ kind: "rejected", rejection });
  });

  it("orders no unit about", async () => {
    await click(CAPITAL);
    game.toggleRoadTool();
    await game.orderTo({ col: NEXT, row: 0 });
    expect([submitted.length, game.reach]).toStrictEqual([0, null]);
  });

  it("goes on Escape after the grid panel and before the rest: the road, then the tool", async () => {
    game.openSettlement(CAPITAL);
    game.toggleRoadTool();
    await answered();
    await click(CAPITAL);
    game.toggleGrid();

    game.escape();
    expect([game.gridOpen, game.roadTool?.start]).toStrictEqual([false, CAPITAL]);
    game.escape();
    expect([game.roadTool?.on, game.roadTool?.start]).toStrictEqual([true, null]);
    game.escape();
    expect([game.roadTool?.on, game.settlement?.name]).toStrictEqual([false, "Landfall"]);
    game.escape();
    expect(game.settlement).toBeNull();
  });

  it("makes way for a tile a panel leads to, and does not follow into another game", async () => {
    game.toggleRoadTool();
    game.showTile(PLAIN);
    expect([game.roadTool?.on, game.inspected?.details.index]).toStrictEqual([false, PLAIN]);
    game.toggleRoadTool();
    await game.startNewGame();
    expect(game.roadTool?.on).toBe(false);
  });

  it("is nowhere in a scenario without roads to lay", async () => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL] }, ROW);
    await game.startNewGame();
    game.toggleRoadTool();
    expect([game.roadTool, game.roadSketch, game.roadDraft]).toStrictEqual([null, null, null]);
  });
});

describe("the trading desk", () => {
  let game: ActiveGame;
  const stock = (resource: "credits" | "metals" | "oil", quantity: number, limit: number | null = null) => ({
    resource,
    quantity,
    income: 0,
    depletion: 0,
    limit,
  });
  /** What the viewer holds, and the room there is for more oil out of 100. */
  const holding = (metals: number, oil: number) => {
    snapshot = snapshotOf(
      COLUMNS,
      {
        settlements: [LANDFALL],
        resources: [stock("credits", 1000), stock("metals", metals), stock("oil", oil, 100)],
        market: marketWith({ oil: { room: 100 - oil } }),
      },
      ROW,
    );
  };

  beforeEach(async () => {
    holding(60, 88);
    submitted.length = 0;
    game = createActiveGame();
    await game.startNewGame();
  });
  afterEach(() => {
    rejection = null;
    turnRefusal = null;
  });

  it("makes a deal up within what is held and what there is room for", () => {
    game.putInDeal("metals", -4);
    game.putInDeal("oil", 9);
    expect(game.deal).toStrictEqual({ metals: -4, oil: 2 });
    game.putInDeal("metals", -90);
    game.putInDeal("oil", 0);
    expect(game.deal).toStrictEqual({ metals: -6 });
    game.putInDeal("food", 3);
    expect(game.deal, "the market does not trade it").toStrictEqual({ metals: -6 });
  });

  it("makes the deal as one, and starts another", async () => {
    await game.makeDeal();
    expect(submitted, "nothing in it").toStrictEqual([]);
    game.toggleMarket();
    game.putInDeal("metals", 7);
    game.putInDeal("oil", -4);
    await game.makeDeal();
    expect(submitted).toStrictEqual([{ type: "trade", lots: { metals: 7, oil: -4 } }]);
    expect(game.deal).toStrictEqual({});
    expect(game.marketOpen, "for another").toBe(true);
  });

  it("leaves the deal as it was when it is refused", async () => {
    rejection = { kind: "tradeRefused", message: "no trade" };
    game.putInDeal("metals", 7);
    await game.makeDeal();
    expect(game.deal).toStrictEqual({ metals: 7 });
    expect(game.log.at(-1)).toStrictEqual({ kind: "rejected", rejection });
  });

  it("trades what an order lacks without a word on the deal being made up", async () => {
    game.putInDeal("oil", -4);
    await game.orderTrade({ metals: 7 });
    expect(submitted).toStrictEqual([{ type: "trade", lots: { metals: 7 } }]);
    expect(game.deal).toStrictEqual({ oil: -4 });
  });

  it("only keeps in the deal what can still be sold and bought after a turn", async () => {
    game.putInDeal("metals", -6);
    game.putInDeal("oil", 2);
    holding(20, 100);
    await game.endTurn();
    expect(game.deal).toStrictEqual({ metals: -2 });
  });

  it("closes first on Escape, keeping the deal for the next time", () => {
    game.showTile(PLAIN);
    game.toggleGrid();
    game.toggleMarket();
    game.putInDeal("metals", 7);

    game.escape();
    expect([game.marketOpen, game.gridOpen, game.deal]).toStrictEqual([false, true, { metals: 7 }]);
    game.escape();
    expect([game.gridOpen, game.inspected?.details.index]).toStrictEqual([false, PLAIN]);
  });

  it("makes way for the grid panel, open already or not", async () => {
    game.toggleMarket();
    game.toggleGrid();
    expect([game.marketOpen, game.gridOpen]).toStrictEqual([false, true]);
    game.toggleMarket();
    game.toggleGrid();
    expect([game.marketOpen, game.gridOpen], "it was behind the desk").toStrictEqual([false, true]);

    game.closeGrid();
    turnRefusal = { kind: "gridShort", buildings: [], message: "not enough electricity" };
    game.toggleMarket();
    await game.endTurn();
    expect([game.marketOpen, game.gridOpen], "what keeps the turn from ending").toStrictEqual([false, true]);
  });

  it("does not follow into another game", async () => {
    game.toggleMarket();
    game.putInDeal("metals", 7);
    await game.startNewGame();
    expect([game.marketOpen, game.deal]).toStrictEqual([false, {}]);
  });

  it("is nowhere in a scenario without a market", async () => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL] }, ROW);
    await game.startNewGame();
    game.toggleMarket();
    expect([game.market, game.marketOpen, game.deal]).toStrictEqual([null, false, {}]);
  });
});

describe("the settlements raiders sacked", () => {
  let game: ActiveGame;
  const sack = (left: number): GameEvent => ({
    type: "settlementSacked",
    nation: VIEWER,
    from: 2,
    settlement: CAPITAL,
    tile: CAPITAL,
    stolen: { credits: 164 },
    left,
    razed: [],
  });
  const event: WaitingEvent = {
    number: 1,
    icon: "population",
    settlement: null,
    unit: null,
    title: "Event",
    text: "",
    options: [],
  };
  const waiting = (...events: WaitingEvent[]) => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL], waiting: events, market: marketWith() }, ROW);
  };

  beforeEach(async () => {
    waiting();
    game = createActiveGame();
    await game.startNewGame();
  });

  it("are told of one after the other once the turn is over, before any event", async () => {
    waiting(event);
    listener({ type: "events", events: [sack(600), sack(20), { ...sack(5), nation: 1 } as GameEvent] });
    expect(game.sackReport, "the turn is not over").toBeNull();
    await game.endTurn();
    expect(game.sackReport).toMatchObject({ name: LANDFALL.name, left: 600, stolen: { credits: 164 } });
    expect(game.eventShown).toBe(false);
    game.closeSackReport();
    expect([game.sackReport?.left, game.eventShown]).toStrictEqual([20, false]);
    game.escape();
    expect([game.sackReport, game.eventShown]).toStrictEqual([null, true]);
  });

  it("are forgotten with the game", async () => {
    listener({ type: "events", events: [sack(600)] });
    await game.endTurn();
    expect(game.sackReport).not.toBeNull();
    await game.startNewGame();
    expect(game.sackReport).toBeNull();
  });
});

describe("the events that wait for an answer", () => {
  let game: ActiveGame;
  const event = (number: number, does: Consequence[]): WaitingEvent => ({
    number,
    icon: "population",
    settlement: CAPITAL,
    unit: null,
    title: `Event ${number}`,
    text: "",
    options: [
      { id: "fine", text: "Fine", cost: {}, closed: null, does: [{ type: "nothing" }] },
      { id: "risk", text: "Risk it", cost: {}, closed: null, does },
    ],
  });
  const loss: Consequence = { type: "people", settlement: CAPITAL, change: -5 };
  const risk: Consequence = { type: "chance", percent: 40, then: [loss], otherwise: [{ type: "nothing" }] };
  const waiting = (...events: WaitingEvent[]) => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL], waiting: events, market: marketWith() }, ROW);
  };

  beforeEach(async () => {
    waiting();
    submitted.length = 0;
    turnRefusal = null;
    game = createActiveGame();
    await game.startNewGame();
  });

  it("show as they come, one after the other, until they are all answered", async () => {
    expect([game.events.length, game.eventShown]).toStrictEqual([0, false]);
    waiting(event(1, []), event(2, []));
    await game.endTurn();
    expect([game.events.length, game.eventShown]).toStrictEqual([2, true]);

    waiting(event(2, []));
    await game.answerEvent("fine");
    expect(submitted).toStrictEqual([{ type: "answerEvent", event: 1, option: "fine" }]);
    expect([game.events[0].title, game.eventShown], "nothing was left to chance").toStrictEqual(["Event 2", true]);

    waiting();
    await game.answerEvent("fine");
    expect(game.eventShown).toBe(false);
    await game.answerEvent("fine");
    expect(submitted, "there is none to answer").toHaveLength(2);
  });

  it("tell what came of a chance before the next one shows", async () => {
    waiting(event(1, [risk]), event(2, []));
    await game.endTurn();
    waiting(event(2, []));
    listener({
      type: "events",
      events: [
        { type: "incidentAnswered", nation: VIEWER, number: 1, title: "Event 1", option: "Risk it", came: [loss] },
      ],
    });
    await game.answerEvent("risk");
    expect(game.eventOutcome).toStrictEqual({
      icon: "population",
      title: "Event 1",
      about: "Landfall",
      tile: CAPITAL,
      chosen: "Risk it",
      came: [{ type: "people", settlement: null, change: -5 }],
    });
    game.escape();
    expect([game.eventOutcome, game.events[0].title, game.eventShown]).toStrictEqual([null, "Event 2", true]);
  });

  it("stay put aside until they are asked for, or a turn is refused for them", async () => {
    waiting(event(1, []));
    await game.endTurn();
    game.escape();
    expect([game.eventShown, game.events.length]).toStrictEqual([false, 1]);
    game.showEvent(true);
    expect(game.eventShown).toBe(true);
    game.showEvent(false);
    turnRefusal = { kind: "eventsWaiting", events: [1], message: "an event waits for an answer" };
    await game.endTurn();
    expect(game.eventShown).toBe(true);
  });

  it("make way for the market, to buy what an option asks, and for the grid panel", async () => {
    waiting(event(1, []));
    await game.endTurn();
    game.toggleMarket();
    expect([game.marketOpen, game.eventShown]).toStrictEqual([true, false]);
    game.escape();
    expect([game.marketOpen, game.eventShown], "back where the player was").toStrictEqual([false, true]);
    game.toggleGrid();
    expect([game.gridOpen, game.eventShown]).toStrictEqual([true, false]);
  });

  it("keep an answer that is refused from doing anything", async () => {
    waiting(event(1, [risk]));
    await game.endTurn();
    rejection = { kind: "insufficientResources", message: "not enough credits" };
    await game.answerEvent("risk");
    rejection = null;
    expect([game.eventOutcome, game.eventShown]).toStrictEqual([null, true]);
  });
});

describe("the technologies discovered", () => {
  let game: ActiveGame;
  const discovered = (technology: string, nation = VIEWER): GameEvent => ({
    type: "technologyDiscovered",
    nation,
    technology,
  });
  const happens = (...events: GameEvent[]) => listener({ type: "events", events });
  const points: Consequence = { type: "research", points: 20, lost: 0 };
  const event = (number: number, does: Consequence[]): WaitingEvent => ({
    number,
    icon: "research",
    settlement: null,
    unit: null,
    title: `Event ${number}`,
    text: "",
    options: [{ id: "study", text: "Study it", cost: {}, closed: null, does }],
  });
  const waiting = (...events: WaitingEvent[]) => {
    snapshot = snapshotOf(
      COLUMNS,
      { settlements: [LANDFALL], waiting: events, research: researchOfNone(), market: marketWith() },
      ROW,
    );
  };
  const shown = () => ({
    sacked: game.sackReport !== null,
    technology: game.discoveryReport?.technology.name ?? null,
    event: game.eventShown,
  });

  beforeEach(async () => {
    waiting();
    turnRefusal = null;
    game = createActiveGame();
    await game.startNewGame();
  });

  it("are told of one after the other once the turn is over, and no rival's", async () => {
    happens(discovered("census"), discovered("beacons", 1), discovered("drilling"));
    expect(game.discoveryReport, "the turn is not over").toBeNull();
    await game.endTurn();
    expect(game.discoveryReport).toMatchObject({ technology: { id: "census" }, place: 1, count: 2, next: "Drilling" });
    game.closeDiscoveryReport();
    expect(game.discoveryReport).toMatchObject({ technology: { id: "drilling" }, place: 2, count: 2, next: null });
    game.escape();
    expect(game.discoveryReport).toBeNull();

    happens(discovered("drafts"));
    await game.endTurn();
    expect(game.discoveryReport, "counted anew").toMatchObject({ place: 1, count: 1 });
  });

  it("are told of in the middle of a turn, as soon as an answer brings one", async () => {
    waiting(event(1, [points]), event(2, []));
    await game.endTurn();
    waiting(event(2, []));
    happens(discovered("census"));
    await game.answerEvent("study");
    expect(shown()).toStrictEqual({ sacked: false, technology: "Census", event: false });
    game.closeDiscoveryReport();
    expect(shown(), "the next event waited").toStrictEqual({ sacked: false, technology: null, event: true });
  });

  it("wait for what came of the answer that brought them, and for a settlement that was sacked", async () => {
    waiting(event(1, [{ type: "chance", percent: 50, then: [points], otherwise: [{ type: "nothing" }] }]));
    await game.endTurn();
    waiting();
    happens(
      { type: "incidentAnswered", nation: VIEWER, number: 1, title: "Event 1", option: "Study it", came: [points] },
      discovered("census"),
    );
    await game.answerEvent("study");
    expect(shown(), "what came of it").toStrictEqual({ sacked: false, technology: null, event: true });
    game.escape();
    expect(shown()).toStrictEqual({ sacked: false, technology: "Census", event: false });
    game.escape();

    happens(discovered("drilling"), {
      type: "settlementSacked",
      nation: VIEWER,
      from: 2,
      settlement: CAPITAL,
      tile: CAPITAL,
      stolen: {},
      left: 20,
      razed: [],
    });
    await game.endTurn();
    expect(shown()).toStrictEqual({ sacked: true, technology: null, event: false });
    game.escape();
    expect(shown()).toStrictEqual({ sacked: false, technology: "Drilling", event: false });
  });

  it("are read of once the research screen opens, the next one waiting behind it", async () => {
    happens(discovered("census"), discovered("drilling"));
    await game.endTurn();
    game.seekTechnology("census");
    expect([game.researchOpen, game.discoveryReport]).toStrictEqual([true, null]);
    game.closeResearch();
    expect(game.discoveryReport?.technology.name).toBe("Drilling");
    game.toggleResearch();
    game.toggleResearch();
    expect([game.researchOpen, game.discoveryReport]).toStrictEqual([false, null]);
  });

  it("come back after the market, which tells nothing of them", async () => {
    happens(discovered("census"));
    await game.endTurn();
    game.toggleMarket();
    expect(game.discoveryReport).toBeNull();
    game.escape();
    expect(game.discoveryReport?.technology.name).toBe("Census");
  });

  it("are forgotten with the game", async () => {
    happens(discovered("census"));
    await game.endTurn();
    await game.startNewGame();
    expect(game.discoveryReport).toBeNull();
  });
});

describe("the research screen", () => {
  let game: ActiveGame;

  beforeEach(async () => {
    const view = { settlements: [LANDFALL], research: researchOfNone(), market: marketWith() };
    snapshot = snapshotOf(COLUMNS, view, ROW);
    submitted.length = 0;
    game = createActiveGame();
    await game.startNewGame();
  });

  it("orders what to learn, one after the other", async () => {
    game.toggleResearch();
    await game.orderResearch(["drilling", "census"]);
    expect(submitted).toStrictEqual([{ type: "research", queue: ["drilling", "census"] }]);
    expect(game.researchOpen, "for another").toBe(true);
  });

  it("takes the place of the trading desk, and makes way for it", () => {
    game.toggleMarket();
    game.toggleResearch();
    expect([game.marketOpen, game.researchOpen]).toStrictEqual([false, true]);
    game.toggleMarket();
    expect([game.marketOpen, game.researchOpen]).toStrictEqual([true, false]);
  });

  it("closes first on Escape, over the grid panel, and makes way for it", () => {
    game.toggleGrid();
    game.toggleResearch();
    game.escape();
    expect([game.researchOpen, game.gridOpen]).toStrictEqual([false, true]);
    game.toggleResearch();
    game.toggleGrid();
    expect([game.researchOpen, game.gridOpen]).toStrictEqual([false, true]);
  });

  it("opens on what an order needs, and on nothing in particular the next time", () => {
    game.seekTechnology("drilling");
    expect([game.researchOpen, game.soughtTechnology]).toStrictEqual([true, "drilling"]);
    game.toggleResearch();
    game.toggleResearch();
    expect([game.researchOpen, game.soughtTechnology]).toStrictEqual([true, null]);
  });

  it("is nowhere in a scenario without research", async () => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL] }, ROW);
    await game.startNewGame();
    game.toggleResearch();
    game.seekTechnology("drilling");
    expect([game.research, game.researchOpen]).toStrictEqual([null, false]);
  });
});

describe("the whole map, for debugging", () => {
  let game: ActiveGame;

  beforeEach(async () => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL] }, ROW);
    game = createActiveGame();
    await game.startNewGame();
    wholeMaps.length = 0;
  });

  it("is sent at once, then with everything that changes, until it is switched off", async () => {
    await game.toggleWholeMap();
    await game.endTurn();
    expect([game.wholeMap, wholeMaps]).toStrictEqual([true, [true, true]]);
    await game.toggleWholeMap();
    expect([game.wholeMap, wholeMaps]).toStrictEqual([false, [true, true, false]]);
  });

  it("leaves the player where they were", async () => {
    await game.selectOrInspect({ col: SECOND_UNIT, row: 0 });
    const { focusTile } = game;
    // another unit comes first in what is sent
    snapshot = snapshotOf(
      COLUMNS,
      { settlements: [LANDFALL] },
      ROW.map((tile, index) => ({ ...tile, unit: index === SECOND_UNIT || index === PLAIN })),
    );
    await game.toggleWholeMap();
    expect(game.focusTile, "the camera stays").toBe(focusTile);
    expect(game.selected).not.toBeNull();
  });

  it("is kept for the next game", async () => {
    await game.toggleWholeMap();
    await game.startNewGame();
    expect([game.wholeMap, wholeMaps]).toStrictEqual([true, [true, true]]);
  });
});

describe("a turn being resolved", () => {
  let game: ActiveGame;
  let resolve: () => void;

  beforeEach(async () => {
    snapshot = snapshotOf(COLUMNS, { settlements: [LANDFALL] }, ROW);
    submitted.length = 0;
    game = createActiveGame();
    await game.startNewGame();
    turnResolved = new Promise((done) => (resolve = done));
    vi.useFakeTimers();
  });
  afterEach(() => {
    turnResolved = Promise.resolve();
    vi.useRealTimers();
  });

  it("only says so once it takes long", async () => {
    const turn = game.endTurn();
    await vi.advanceTimersByTimeAsync(SLOW_TURN - 1);
    expect(game.slowTurn).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(game.slowTurn).toBe(true);
    resolve();
    await turn;
    expect(game.slowTurn).toBe(false);
  });

  it("never does when it is quick", async () => {
    const turn = game.endTurn();
    await vi.advanceTimersByTimeAsync(50);
    resolve();
    await turn;
    await vi.advanceTimersByTimeAsync(2 * SLOW_TURN);
    expect(game.slowTurn).toBe(false);
  });

  it("takes no order from its very start, nor a new game", async () => {
    const turn = game.endTurn();
    await game.orderRaise(CAPITAL);
    await game.orderTrade({ metals: 7 });
    await game.startNewGame();
    expect(submitted).toStrictEqual([]);
    expect(game.world).not.toBeNull();
    resolve();
    await turn;
  });
});
