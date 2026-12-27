import { describe, expect, it } from "vitest";

import { RESOURCES, type ResourceStock, type StoredResource } from "../resources";
import { type BuildingLevelMeta, BuildingState, type GridMeta, type ProjectionMeta } from "../session/protocol";
import { balanceText, effectText, heldText } from "../ui/grid/gridText";
import { NO_GRID, balanceOf, effectOfSwitch, effectOfWorks, gridBuildingsOf, gridOf } from "./grid";
import type { BuildingView, WorldState } from "./worldState";

const GRID: GridMeta = { supply: 7, demand: 5, settlements: 1, coming: -3, short: [], dark: [] };

/** A projection's meta: the viewer, nation 0, with `grid`, and a rival whose electricity is not shown. */
const metaOf = (grid: GridMeta) =>
  ({
    viewer: 0,
    nations: [
      { id: 0, name: "Viewer", resources: [], grid, districtOffers: [] },
      { id: 1, name: "Rival", resources: [], grid: null, districtOffers: [] },
    ],
  }) as unknown as ProjectionMeta;

describe("the viewer's electricity", () => {
  it("is what core forecasts, and nothing before a game or for a rival", () => {
    expect(gridOf(metaOf(GRID), 0)).toBe(GRID);
    expect(gridOf(metaOf(GRID), 1)).toBe(NO_GRID);
    expect(gridOf(null, 0)).toBe(NO_GRID);
  });

  it("reads as a balance, never as a stock", () => {
    const stocks = Object.fromEntries(
      RESOURCES.map((resource) => [resource, { quantity: 1240, income: 0, depletion: 0, limit: null }]),
    ) as Record<StoredResource, ResourceStock>;
    expect(balanceOf(GRID)).toBe(2);
    expect(balanceText(GRID)).toBe("2 to spare");
    expect(balanceText({ ...GRID, demand: 8 })).toBe("1 short");
    expect(balanceText({ ...GRID, demand: 7 })).toBe("none to spare");
    expect(heldText("electricity", stocks, GRID)).toBe("2 to spare");
    expect(heldText("credits", stocks, GRID)).toBe("1,240 stored");
    const capped = { ...stocks, oil: { quantity: 40, income: 0, depletion: 0, limit: 100 } };
    expect(heldText("oil", capped, GRID)).toBe("40 of 100 stored");
    const over = { ...stocks, oil: { ...capped.oil, quantity: 190 } };
    expect(heldText("oil", over, GRID)).toBe("190 stored, room for 100");
  });
});

describe("what an order does to the electricity", () => {
  it("counts the works already under way with the ones ordered, which finish later", () => {
    expect(effectOfWorks(GRID, -1)).toStrictEqual({ from: 2, to: -2 });
    expect(effectOfWorks(GRID, 0), "nothing made nor drawn").toBeUndefined();
  });

  it("is had at once from a switch", () => {
    expect(effectOfSwitch(GRID, -2, false), "a mine off").toStrictEqual({ from: 2, to: 4 });
    expect(effectOfSwitch(GRID, -2, true), "and on again").toStrictEqual({ from: 2, to: 0 });
    expect(effectOfSwitch(GRID, 3, false), "a plant off").toStrictEqual({ from: 2, to: -1 });
    expect(effectOfSwitch(GRID, 0, false)).toBeUndefined();
  });

  it("reads as a change of the balance", () => {
    expect(effectText({ from: 2, to: -1 })).toBe("+2 → −1");
  });
});

describe("the buildings on the grid", () => {
  const levelOf = (made: number, drawn: number): BuildingLevelMeta => ({
    sprite: "",
    cost: {},
    turns: 1,
    maintenance: drawn ? { credits: 1, electricity: drawn } : { credits: 1 },
    production: made ? { electricity: made } : {},
    housing: 0,
    stores: {},
    outpost: null,
  });
  const template = (id: string, ...levels: BuildingLevelMeta[]) => ({ id, type: id, deposit: null, levels });

  const building = (id: number, type: string, level: number, overrides: Partial<BuildingView> = {}): BuildingView => ({
    id,
    tile: 10 + id,
    owner: 0,
    template: type,
    type,
    level,
    sprite: "",
    levels: 2,
    state: 0,
    turnsLeft: 0,
    turnsTotal: 0,
    ...overrides,
  });

  const worldOf = (grid: GridMeta, ...buildings: BuildingView[]) =>
    ({
      columns: 8,
      buildings: new Map(buildings.map((building) => [building.id, building])),
      meta: {
        ...metaOf(grid),
        settlements: [],
        buildingTemplates: [
          template("mine", levelOf(0, 1), levelOf(0, 2)),
          template("solar_plant", levelOf(3, 0)),
          template("shrine", levelOf(0, 0)),
        ],
      },
    }) as unknown as WorldState;

  it("are listed as they are served: the plants, then the first built first", () => {
    const world = worldOf(
      { ...GRID, short: [4] },
      building(4, "mine", 1),
      building(3, "solar_plant", 1),
      building(1, "mine", 2, { state: BuildingState.SwitchedOff }),
    );
    expect(gridBuildingsOf(world)).toStrictEqual([
      {
        id: 3,
        tile: 13,
        coords: { col: 5, row: 1 },
        type: "solar_plant",
        level: 1,
        power: 3,
        housing: 0,
        on: true,
        short: false,
        cutOff: false,
      },
      {
        id: 1,
        tile: 11,
        coords: { col: 3, row: 1 },
        type: "mine",
        level: 2,
        power: -2,
        housing: 0,
        on: false,
        short: false,
        cutOff: false,
      },
      {
        id: 4,
        tile: 14,
        coords: { col: 6, row: 1 },
        type: "mine",
        level: 1,
        power: -1,
        housing: 0,
        on: true,
        short: true,
        cutOff: false,
      },
    ]);
  });

  it("name those cut off, which are off the grid whatever their switch says", () => {
    const world = worldOf(GRID, building(0, "mine", 1), building(1, "mine", 1));
    const [viewer, rival] = world.meta.nations;
    world.meta.nations = [
      { ...viewer, outposts: { surcharge: {}, refusal: null, buildings: [], hosts: {}, cutOff: [1] } },
      rival,
    ];
    expect(gridBuildingsOf(world).map(({ id, cutOff }) => [id, cutOff])).toStrictEqual([
      [0, false],
      [1, true],
    ]);
  });

  it("leave out a rival's, one still being built, and what has no use for electricity", () => {
    const world = worldOf(
      GRID,
      building(0, "mine", 1, { owner: 1 }),
      building(1, "mine", 0, { state: BuildingState.UnderConstruction }),
      building(2, "shrine", 1),
      building(3, "unheard_of", 1, { template: null }),
    );
    expect(gridBuildingsOf(world)).toStrictEqual([]);
  });
});
