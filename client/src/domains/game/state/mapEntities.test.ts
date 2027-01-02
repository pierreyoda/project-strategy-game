import { describe, expect, it } from "vitest";

import { GARRISONED_SETTLEMENT, garrisonPlacement } from "../../map/entities";
import { TerrainKind } from "../../map/terrain";
import { Vegetation } from "../../map/vegetation";
import { NATION_COLORS, nationColor, ownerColor } from "../nations";
import {
  type BuildingLevelMeta,
  BuildingState,
  type ProjectionMeta,
  TileFlags,
  TileVisibility,
  UNKNOWN_BUILDING_KIND,
  type WorldSnapshotData,
} from "../session/protocol";
import { constructionsOf, mapEntitiesOf } from "./mapEntities";
import { BANDITS, CAMP, CAMP_IN_SIGHT, TIERS, worldOf } from "./testWorld";
import { applyProjection } from "./worldState";

const level = (sprite: string): BuildingLevelMeta => ({
  sprite,
  cost: {},
  turns: 3,
  maintenance: {},
  production: {},
  housing: 0,
  stores: {},
  outpost: null,
});

/** A mine whose third level reuses the second's art, as a script may. */
const meta: ProjectionMeta = {
  version: 1,
  turn: 1,
  viewer: 0,
  wholeMap: false,
  activeNation: 0,
  nations: [],
  settlements: [],
  buildingTemplates: [
    {
      id: "mine",
      type: "mine",
      deposit: "metals",
      beside: null,
      lair: false,
      levels: [level("mine_1"), level("mine_2"), level("mine_2")],
    },
  ],
  tiers: [],
  unitTemplates: [],
  lairs: [],
  technologies: [],
  alerts: [],
  alertsLog: [],
  combat: null,
  outcome: null,
};

const none = () => ({ ids: new Uint32Array(), tiles: new Uint32Array(), owners: new Uint16Array() });

/** Buildings as the simulation sends them: `[tile, owner, kind, level, state, turnsLeft, turnsTotal]`. */
const buildings = (...rows: [number, number, number, number, number, number, number][]) => ({
  ids: new Uint32Array(rows.map((_, id) => id)),
  tiles: new Uint32Array(rows.map(([tile]) => tile)),
  owners: new Uint16Array(rows.map(([, owner]) => owner)),
  kinds: new Uint8Array(rows.map(([, , kind]) => kind)),
  levels: new Uint8Array(rows.map(([, , , level]) => level)),
  states: new Uint8Array(rows.map(([, , , , state]) => state)),
  turnsLeft: new Uint16Array(rows.map(([, , , , , turnsLeft]) => turnsLeft)),
  turnsTotal: new Uint16Array(rows.map(([, , , , , , turnsTotal]) => turnsTotal)),
});

const { UnderConstruction, Upgrading } = BuildingState;

/**
 * A 5 × 1 strip: the viewer's mine going up, its level 2 mine being raised to 3, a rival's mine going
 * up - sent without its turns - the viewer's level 3 mine, and a building of a template nobody
 * registered.
 */
const snapshot = (): WorldSnapshotData => ({
  meta,
  columns: 5,
  rows: 1,
  terrain: new Uint8Array(5).fill(TerrainKind.Flat),
  vegetation: new Uint8Array(5).fill(Vegetation.None),
  elevations: new Int16Array(5),
  visibility: new Uint8Array(5).fill(2),
  tileOwner: new Uint16Array(5).fill(0xffff),
  tileSphere: new Uint16Array(5).fill(0xffff),
  tileFlags: new Uint8Array(5),
  tileRoads: new Uint8Array(5),
  units: {
    ...none(),
    companies: new Uint8Array(),
    suppressed: new Uint8Array(),
    lost: new Uint8Array(),
    kinds: new Uint8Array(),
    movementLeft: new Uint8Array(),
    turnsUnsupplied: new Uint8Array(),
    tiers: new Uint8Array(),
    experience: new Uint32Array(),
    states: new Uint8Array(),
  },
  settlements: { ...none(), stages: new Uint8Array() },
  buildings: buildings(
    [0, 0, 0, 0, UnderConstruction, 2, 3],
    [1, 0, 0, 2, Upgrading, 1, 4],
    [2, 1, 0, 0, UnderConstruction, 0, 0],
    [3, 0, 0, 3, 0, 0, 0],
    [4, 0, UNKNOWN_BUILDING_KIND, 1, 0, 0, 0],
  ),
  deposits: {
    ...none(),
    resources: new Uint8Array(),
    levels: new Uint8Array(),
    quantities: new Uint32Array(),
    recharges: new Uint32Array(),
    turnsLeft: new Uint16Array(),
  },
});

const world = () => applyProjection(null, { kind: "full", snapshot: snapshot() }).state;

describe("buildings on the map", () => {
  it("are drawn with the sprite their template names for their level", () => {
    const drawn = mapEntitiesOf(world()).map(({ tile, sprite, ghost }) => ({ tile, base: sprite.base, ghost }));
    expect(drawn).toStrictEqual([
      // still going up: drawn as the level 1 it will be, faded
      { tile: 0, base: "mine_1.png", ghost: true },
      // being raised: drawn as the level it works at, not faded
      { tile: 1, base: "mine_2.png", ghost: false },
      // a rival's scaffolding shows as much as the viewer's
      { tile: 2, base: "mine_1.png", ghost: true },
      // a level may reuse another's art: the template's call, not a naming rule
      { tile: 3, base: "mine_2.png", ghost: false },
      // and a building nobody can name is left off the map rather than drawn as another
    ]);
  });

  it("carry their sprite and their template's level count to the panels", () => {
    const views = [...world().buildings.values()].map(({ sprite, levels }) => ({ sprite, levels }));
    expect(views).toStrictEqual([
      { sprite: "mine_1", levels: 3 },
      { sprite: "mine_2", levels: 3 },
      { sprite: "mine_1", levels: 3 },
      { sprite: "mine_2", levels: 3 },
      { sprite: null, levels: 0 },
    ]);
  });

  it("show the progress of the viewer's own works only", () => {
    expect(constructionsOf(world())).toStrictEqual([
      { id: 0, tile: 0, turnsLeft: 2, turnsTotal: 3 },
      { id: 1, tile: 1, turnsLeft: 1, turnsTotal: 4 },
    ]);
  });
});

describe("buildings at work on the map", () => {
  const { Halted, SwitchedOff, Unpowered } = BuildingState;
  /** The tiles whose building gives off smoke, for buildings in the given states, one a tile. */
  const emitting = (states: number[], changes: Partial<WorldSnapshotData> = {}) => {
    const rows = states.map((state, tile): Parameters<typeof buildings>[number] => [tile, tile % 2, 0, 2, state, 0, 0]);
    const state = applyProjection(null, {
      kind: "full",
      snapshot: { ...snapshot(), buildings: buildings(...rows), ...changes },
    }).state;
    return mapEntitiesOf(state)
      .filter(({ emits }) => emits)
      .map(({ tile }) => tile);
  };

  it("are those making something, an upgrade under way or not", () => {
    expect(emitting([0, Upgrading, UnderConstruction])).toStrictEqual([0, 1]);
    expect(emitting([Halted, SwitchedOff, Unpowered, Upgrading | Unpowered])).toStrictEqual([]);
  });

  it("are grey when they stand without working, and not while they go up", () => {
    const states = [0, UnderConstruction, Halted, SwitchedOff, Upgrading | Unpowered];
    const rows = states.map((state, tile): Parameters<typeof buildings>[number] => [tile, 0, 0, 2, state, 0, 0]);
    const full = { ...snapshot(), buildings: buildings(...rows) };
    const drawn = mapEntitiesOf(applyProjection(null, { kind: "full", snapshot: full }).state);
    expect(drawn.map(({ tile, disabled }) => [tile, disabled])).toStrictEqual([
      [0, false],
      [1, false],
      [2, true],
      [3, true],
      [4, true],
    ]);
  });

  it("are told of only where the viewer can see", () => {
    const { Unexplored, Fogged, Visible } = TileVisibility;
    expect(
      emitting([0, 0, 0], { visibility: new Uint8Array([Visible, Fogged, Unexplored, Visible, Visible]) }),
    ).toStrictEqual([0]);
  });

  it("are not when a counter or a settlement is drawn over them", () => {
    const at = (tile: number) => ({
      ids: new Uint32Array([0]),
      tiles: new Uint32Array([tile]),
      owners: new Uint16Array([0]),
    });
    expect(
      emitting([0, 0, 0], {
        settlements: { ...at(0), stages: new Uint8Array([0]) },
        units: {
          ...at(1),
          companies: new Uint8Array([4]),
          suppressed: new Uint8Array([0]),
          lost: new Uint8Array([0]),
          kinds: new Uint8Array([0]),
          movementLeft: new Uint8Array([2]),
          turnsUnsupplied: new Uint8Array([0]),
          tiers: new Uint8Array([0]),
          experience: new Uint32Array([0]),
          states: new Uint8Array([0]),
        },
      }),
    ).toStrictEqual([2]);
  });
});

describe("districts on the map", () => {
  it("are drawn where no building stands yet, faded while laid out, in their owner's colours", () => {
    const { District, DistrictWorks, Building } = TileFlags;
    const state = applyProjection(null, {
      kind: "full",
      snapshot: {
        ...snapshot(),
        tileOwner: new Uint16Array([0, 1, 0, 0, 0xffff]),
        tileFlags: new Uint8Array([District, District | DistrictWorks, District | Building, 0, 0]),
        buildings: buildings(),
      },
    }).state;

    const drawn = mapEntitiesOf(state).map(({ tile, sprite, token, tint, ghost }) => ({
      tile,
      base: sprite.base,
      token,
      tint,
      ghost,
    }));
    expect(drawn).toStrictEqual([
      { tile: 0, base: "district_empty.png", token: null, tint: nationColor(0), ghost: false },
      { tile: 1, base: "district_empty.png", token: null, tint: nationColor(1), ghost: true },
      // and the building on the third draws its own ground works
    ]);
  });
});

describe("units on the map", () => {
  /** A rival's infantry, battered, next to the viewer's own at full strength. */
  const withUnits = (): WorldSnapshotData => ({
    ...snapshot(),
    meta: {
      ...meta,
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
          upkeep: {},
          recruitment: null,
        },
      ],
    },
    units: {
      ids: new Uint32Array([0, 1]),
      tiles: new Uint32Array([0, 1]),
      owners: new Uint16Array([0, 1]),
      companies: new Uint8Array([4, 4]),
      suppressed: new Uint8Array([0, 1]),
      lost: new Uint8Array([0, 2]),
      kinds: new Uint8Array([0, 0]),
      movementLeft: new Uint8Array([2, 2]),
      turnsUnsupplied: new Uint8Array([0, 0]),
      tiers: new Uint8Array([0, 0]),
      experience: new Uint32Array([0, 0]),
      states: new Uint8Array([0, 0]),
    },
  });

  it("carry the strength the simulation sent, a rival's as much as the viewer's", () => {
    const state = applyProjection(null, { kind: "full", snapshot: withUnits() }).state;
    const strengths = [...state.units.values()].map(({ strength }) => strength);
    expect(strengths).toStrictEqual([
      { companies: 4, suppressed: 0, lost: 0 },
      { companies: 4, suppressed: 1, lost: 2 },
    ]);
    const counters = mapEntitiesOf(state)
      .filter(({ strength }) => strength !== undefined)
      .map(({ tile, strength }) => ({ tile, strength }));
    expect(counters).toStrictEqual([
      { tile: 0, strength: { companies: 4, suppressed: 0, lost: 0 } },
      { tile: 1, strength: { companies: 4, suppressed: 1, lost: 2 } },
    ]);
  });

  it("carry the chevrons of their tier, a rival's as much as the viewer's", () => {
    const { meta, units, ...rest } = withUnits();
    const seasoned = { ...rest, meta: { ...meta, tiers: TIERS }, units: { ...units, tiers: new Uint8Array([0, 2]) } };
    const chevronsOf = (snapshot: WorldSnapshotData) =>
      mapEntitiesOf(applyProjection(null, { kind: "full", snapshot }).state)
        .filter(({ strength }) => strength !== undefined)
        .map(({ chevrons }) => chevrons);
    expect(chevronsOf(seasoned)).toStrictEqual([0, 2]);
    // and none in a scenario without tiers
    expect(chevronsOf(withUnits())).toStrictEqual([undefined, undefined]);
  });

  it("share the tile of a settlement they stand in, and have any other to themselves", () => {
    // one settlement under the viewer's unit, one with nobody in it
    const settlements = {
      ids: new Uint32Array([0, 1]),
      tiles: new Uint32Array([0, 3]),
      owners: new Uint16Array([0, 0]),
      stages: new Uint8Array([0, 2]),
    };
    // and a mine on the tile of the first
    const mine = buildings([0, 0, 0, 1, 0, 0, 0]);
    const full = { ...withUnits(), settlements, buildings: mine };
    const drawn = mapEntitiesOf(applyProjection(null, { kind: "full", snapshot: full }).state);
    expect(drawn.map(({ tile, sprite, placement }) => [tile, sprite.base, placement])).toStrictEqual([
      [0, "mine_1.png", GARRISONED_SETTLEMENT],
      [0, "settlement_foothold.png", GARRISONED_SETTLEMENT],
      [3, "settlement_town.png", undefined],
      [0, "infantry_division_formation.png", garrisonPlacement("infantry_division")],
      [1, "infantry_division_formation.png", undefined],
    ]);
  });

  it("are dimmed once they have nothing left to do, but never a rival's: its turn is over whatever it did", () => {
    const { units, ...rest } = withUnits();
    const state = applyProjection(null, {
      kind: "full",
      snapshot: { ...rest, units: { ...units, movementLeft: new Uint8Array([0, 0]) } },
    }).state;
    expect(mapEntitiesOf(state).flatMap(({ spent }) => spent ?? [])).toStrictEqual([true, false]);
  });
});

describe("what belongs to raiders", () => {
  it("is in the colors of their side, which are no nation's", () => {
    const tiles = [{ owner: BANDITS.id, building: [CAMP, 1, 0, 0, 0] as [number, number, number, number, number] }];
    const [camp] = mapEntitiesOf(worldOf(1, { others: [BANDITS], lairs: [CAMP_IN_SIGHT] }, tiles));
    expect(camp).toMatchObject({ tile: 0, tint: ownerColor([BANDITS], BANDITS.id) });
    expect(NATION_COLORS).not.toContain(camp.tint);
    expect(ownerColor([BANDITS], 1), "a nation").toBe(nationColor(1));
  });
});
