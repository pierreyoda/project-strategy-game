import { describe, expect, it } from "vitest";

import { TerrainKind } from "../../map/terrain";
import { BuildingState, type DistrictOffer, type SettlementMeta } from "../session/protocol";
import { NO_GRID } from "./grid";
import {
  BANDITS,
  CAMP_IN_SIGHT,
  MINE,
  NO_OUTPOSTS,
  PLANT,
  RIVAL,
  type TestTile,
  VIEWER,
  holdingsOf,
  offerOf,
  researchOfNone,
  worldOf,
} from "./testWorld";
import { settlementGroundOf, slotFiguresOf, slotOf, tileDetailsOf } from "./tileDetails";

/** The slot of a world's only tile, and its figures, with `grid` for the viewer's electricity. */
const slotOfOnly = (tile: TestTile, grid = NO_GRID) => {
  const state = worldOf(1, { grid }, [tile]);
  const details = tileDetailsOf(state, 0);
  const slot = slotOf(details, VIEWER);
  return { slot, figures: slotFiguresOf(state, details, slot) };
};

const { UnderConstruction, Upgrading, Halted, SwitchedOff, Unpowered } = BuildingState;

describe("a tile's building slot", () => {
  it("is free on the viewer's own land only, as the simulation rules", () => {
    expect(slotOfOnly({ owner: VIEWER, district: "laid out" }).slot).toStrictEqual({ state: "free" });
    expect(slotOfOnly({ district: "laid out" }).slot).toStrictEqual({
      state: "none",
      reason: "Only the nation's own land can be built on.",
    });
    expect(slotOfOnly({ owner: VIEWER, terrain: TerrainKind.ShallowWater }).slot).toStrictEqual({
      state: "none",
      reason: "Nothing can be built on water.",
    });
    expect(slotOfOnly({ owner: RIVAL }).slot.state).toBe("foreign");
  });

  it("takes a district laid out, or a deposit for an extractor", () => {
    expect(slotOfOnly({ owner: VIEWER }).slot).toStrictEqual({
      state: "none",
      reason: "This far from a settlement, only an extractor on its deposit can be built.",
    });
    expect(slotOfOnly({ owner: VIEWER, deposit: ["metals", 2] }).slot).toStrictEqual({ state: "free" });
    expect(slotOfOnly({ owner: VIEWER, deposit: ["metals", 0] }).slot.state, "run dry").toBe("none");
    expect(slotOfOnly({ owner: VIEWER, district: "under way", deposit: ["metals", 2] }).slot.state).toBe("laying");
  });

  it("shows works under way from the building's state, built otherwise", () => {
    const going = slotOfOnly({ owner: VIEWER, building: [PLANT, 0, UnderConstruction, 1, 2] }).slot;
    expect(going).toMatchObject({ state: "construction", turnsLeft: 1, turnsTotal: 2 });

    for (const state of [0, Upgrading, Halted, SwitchedOff, Unpowered]) {
      const standing = slotOfOnly({ owner: VIEWER, building: [MINE, 1, state, 0, 0] }).slot;
      expect(standing.state).toBe("built");
    }
  });
});

describe("land without a district", () => {
  const TERMS = { cost: { credits: 100 }, turns: 2 };
  const NEXT_TO_IT = offerOf(0, [1]);
  const AROUND_THOSE = offerOf(0, [2], { rings: 2 });

  /** The slot of `tile`, `distance` tiles east of a settlement of the viewer's with `offers`. */
  const slotNear = (offers: DistrictOffer[], distance: number, tile: TestTile) => {
    const between: TestTile[] = Array.from({ length: distance - 1 }, () => ({ owner: VIEWER }));
    // room enough east of the tile for the map not to bring it close to the settlement by wrapping round
    const row = [{ owner: VIEWER, settlement: true }, ...between, tile, {}, {}, {}];
    const settlements = [{ id: 0, name: "Landfall", holdings: holdingsOf() }];
    const state = worldOf(row.length, { districtOffers: offers, settlements }, row);
    const details = tileDetailsOf(state, distance);
    const slot = slotOf(details, VIEWER);
    return { slot, figures: slotFiguresOf(state, details, slot) };
  };

  it("takes one next to a settlement of the viewer's, at the settlement's terms", () => {
    const { slot, figures } = slotNear([NEXT_TO_IT], 1, { owner: VIEWER });
    expect(slot).toStrictEqual({ state: "land" });
    expect(figures).toStrictEqual({ district: { settlement: 0, ...TERMS, housing: 500 } });

    expect(slotNear([], 1, { owner: VIEWER }).slot.state, "nothing offered").toBe("none");
    expect(slotNear([NEXT_TO_IT], 1, { owner: VIEWER, terrain: TerrainKind.DeepWater }).slot.state).toBe("none");
    expect(slotNear([NEXT_TO_IT], 1, { owner: RIVAL }).slot.state).toBe("foreign");
  });

  it("takes one two tiles away once those next to the settlement are taken, on nobody's land as well", () => {
    expect(slotNear([NEXT_TO_IT], 2, {}).slot).toStrictEqual({
      state: "none",
      reason: "The tiles next to Landfall come first for its districts.",
    });
    for (const owner of [VIEWER, undefined]) {
      const { slot, figures } = slotNear([AROUND_THOSE], 2, { owner });
      expect(slot).toStrictEqual({ state: "land" });
      expect(figures).toStrictEqual({ district: { settlement: 0, ...TERMS, housing: 500 } });
    }
    // it claims a deposit nobody has, and leaves the choice on one of the nation's own
    expect(slotNear([AROUND_THOSE], 2, { deposit: ["metals", 2] }).slot).toStrictEqual({ state: "land" });
    expect(slotNear([AROUND_THOSE], 2, { owner: VIEWER, deposit: ["metals", 2] }).slot).toStrictEqual({
      state: "free",
    });
    expect(slotNear([AROUND_THOSE], 3, {}).slot, "never further").toStrictEqual({
      state: "none",
      reason: "Only the nation's own land can be built on.",
    });
  });

  it("offers one beside the extractors on a deposit's tile, and none where one stands", () => {
    const onDeposit = slotNear([NEXT_TO_IT], 1, { owner: VIEWER, deposit: ["oil", 3] });
    expect(onDeposit.slot).toStrictEqual({ state: "free" });
    expect(onDeposit.figures).toStrictEqual({ options: [], district: { settlement: 0, ...TERMS, housing: 500 } });

    expect(slotNear([NEXT_TO_IT], 1, { owner: VIEWER, district: "laid out" }).figures.district).toBeUndefined();
  });

  it("says why the settlement cannot have another", () => {
    const refused = offerOf(0, [1], { terms: null, refusal: "it has six already" });
    expect(slotNear([refused], 1, { owner: VIEWER }).slot).toStrictEqual({
      state: "none",
      reason: "No district can be laid out here: it has six already.",
    });
  });
});

describe("a free slot's options", () => {
  const options = (tile: TestTile, grid = NO_GRID) => slotOfOnly({ owner: VIEWER, ...tile }, grid).figures.options;
  const templates = (tile: TestTile) => options(tile)?.map(({ template }) => template);

  it("offer an extractor on a deposit of what it extracts, favoured, with its first level's cost", () => {
    expect(options({ deposit: ["metals", 2], district: "laid out" })).toStrictEqual([
      {
        template: "mine",
        type: "mine",
        sprite: "",
        cost: { credits: 200 },
        turns: 3,
        favoured: "Deposit",
        output: { metals: 5 },
        upkeep: { credits: 3 },
        housing: undefined,
        grid: { from: 0, to: -1 },
      },
      {
        template: "plant",
        type: "plant",
        sprite: "",
        cost: { metals: 50 },
        turns: 2,
        favoured: undefined,
        output: {},
        upkeep: { credits: 2 },
        housing: undefined,
        grid: { from: 0, to: 3 },
      },
    ]);
  });

  it("tell what each does to the electricity once finished, the works already under way with it", () => {
    const grid = { ...NO_GRID, supply: 4, demand: 2, coming: -2 };
    expect(options({ deposit: ["metals", 2], district: "laid out" }, grid)?.map(({ grid }) => grid)).toStrictEqual([
      { from: 2, to: -1 },
      { from: 2, to: 3 },
    ]);
  });

  it("leave an extractor out where there is nothing for it to extract", () => {
    expect(templates({ district: "laid out" })).toStrictEqual(["plant"]);
    expect(templates({ deposit: ["oil", 3], district: "laid out" })).toStrictEqual(["plant"]);
    expect(templates({ deposit: ["metals", 0], district: "laid out" }), "run dry").toStrictEqual(["plant"]);
  });

  it("leave out what extracts nothing where no district is laid out", () => {
    expect(templates({ deposit: ["metals", 2] })).toStrictEqual(["mine"]);
    expect(templates({ deposit: ["oil", 3] }), "nothing extracts oil").toStrictEqual([]);
  });
});

describe("what the nation cannot pay for", () => {
  const credits = { resource: "credits" as const, quantity: 80, income: 30, depletion: 10, limit: null };
  /** The figures of a world's only tile, its nation holding 80 credits, gaining 20 a turn, and nothing else. */
  const figuresOf = (tile: TestTile) => {
    const state = worldOf(1, { resources: [credits] }, [{ owner: VIEWER, ...tile }]);
    const details = tileDetailsOf(state, 0);
    return slotFiguresOf(state, details, slotOf(details, VIEWER));
  };

  it("says what is missing, and in how many turns it is there", () => {
    const [mine, plant] = figuresOf({ deposit: ["metals", 2], district: "laid out" }).options ?? [];
    expect(mine.lacking).toStrictEqual([{ resource: "credits", missing: 120, turns: 6, noRoom: false }]);
    expect(plant.lacking, "no metals coming in").toMatchObject([{ resource: "metals", missing: 50, turns: null }]);
  });

  it("counts for upgrades as well", () => {
    const { upgrade } = figuresOf({ building: [MINE, 1, 0, 0, 0] });
    expect(upgrade?.lacking).toMatchObject([{ resource: "credits", missing: (upgrade?.cost.credits ?? 0) - 80 }]);
  });
});

describe("what the nation has yet to learn", () => {
  const figuresOf = (tile: TestTile, research = researchOfNone()) => {
    const state = worldOf(1, { research }, [{ owner: VIEWER, ...tile }]);
    const details = tileDetailsOf(state, 0);
    return slotFiguresOf(state, details, slotOf(details, VIEWER));
  };

  it("keeps a level from being ordered until it is known", () => {
    const mine: TestTile = { building: [MINE, 1, 0, 0, 0] };
    expect(figuresOf(mine).upgrade?.lock).toMatchObject({ technology: "drilling", status: "open" });
    expect(figuresOf(mine, researchOfNone({ queue: ["drilling"] })).upgrade?.lock).toMatchObject({ status: "current" });
    expect(figuresOf(mine, researchOfNone({ known: ["drilling"] })).upgrade).not.toHaveProperty("lock");
  });

  it("offers what it cannot build yet all the same", () => {
    const research = researchOfNone();
    const outposts = { ...NO_OUTPOSTS, surcharge: { credits: 10 } };
    const state = worldOf(1, { research, outposts }, [{ supplied: true }]);
    const details = tileDetailsOf(state, 0);
    const offered = slotFiguresOf(state, details, slotOf(details, VIEWER)).outposts ?? [];
    expect(offered.map(({ template, lock }) => [template, lock?.name])).toContainEqual(["node", "Beacons"]);
    expect(offered.some(({ lock }) => lock === undefined)).toBe(true);
  });

  it("never offers a lair, which is the raiders' alone", () => {
    const outposts = { ...NO_OUTPOSTS, surcharge: { credits: 10 } };
    const state = worldOf(1, { outposts, lairs: [CAMP_IN_SIGHT], others: [BANDITS] }, [{ supplied: true }]);
    expect(state.meta.buildingTemplates.map(({ id }) => id)).toContain("bandit_camp");
    const details = tileDetailsOf(state, 0);
    const offered = slotFiguresOf(state, details, slotOf(details, VIEWER)).outposts ?? [];
    expect(offered.map(({ template }) => template)).toStrictEqual(["post", "node"]);
  });
});

describe("a building's figures", () => {
  it("are its level's, and the next level's to upgrade to", () => {
    const { figures } = slotOfOnly({ owner: VIEWER, building: [MINE, 1, 0, 0, 0] });
    expect(figures).toStrictEqual({
      output: { metals: 5 },
      upkeep: { credits: 3 },
      power: -1,
      housing: undefined,
      short: false,
      switched: { from: 0, to: 1 },
      upgrade: {
        cost: { credits: 300 },
        turns: 4,
        output: { metals: 8 },
        upkeep: { credits: 4 },
        power: -3,
        housing: undefined,
        grid: { from: 0, to: -2 },
      },
      spent: undefined,
      endsTurn: undefined,
    });
    expect(slotOfOnly({ owner: VIEWER, building: [MINE, 2, 0, 0, 0] }).figures.upgrade, "at its last").toBeUndefined();
  });

  it("tell how many people it houses, at its level and the next, and what it would before it is built", () => {
    const homes = (tile: TestTile) => {
      const state = worldOf(1, {}, [{ owner: VIEWER, ...tile }]);
      const housing = [500, 1200];
      // the mine, with homes in it
      const [mine] = state.meta.buildingTemplates;
      const levels = mine.levels.map((level, index) => ({ ...level, housing: housing[index] }));
      state.meta = { ...state.meta, buildingTemplates: [{ ...mine, levels }] };
      const details = tileDetailsOf(state, 0);
      return slotFiguresOf(state, details, slotOf(details, VIEWER));
    };
    expect(homes({ building: [MINE, 1, 0, 0, 0] })).toMatchObject({ housing: 500, upgrade: { housing: 1200 } });
    expect(homes({ deposit: ["metals", 2] }).options?.[0].housing).toBe(500);
  });

  it("tell what works under way were paid and when they complete", () => {
    // turn 5, two turns left: this turn and the next, which it completes at the end of
    const building = slotOfOnly({ owner: VIEWER, building: [PLANT, 0, UnderConstruction, 2, 2] }).figures;
    expect(building).toMatchObject({ spent: { metals: 50 }, endsTurn: 6 });

    const upgrade = slotOfOnly({ owner: VIEWER, building: [MINE, 1, Upgrading, 1, 4] }).figures;
    expect(upgrade).toMatchObject({ output: { metals: 5 }, spent: { credits: 300 }, endsTurn: 5 });
  });

  it("tell the electricity apart from what is stored: what it draws or makes, and what its switch does", () => {
    const grid = { ...NO_GRID, supply: 4, demand: 2, coming: 1 };
    const mine = (state: number, of = grid) => slotOfOnly({ owner: VIEWER, building: [MINE, 1, state, 0, 0] }, of);
    const plant = slotOfOnly({ owner: VIEWER, building: [PLANT, 1, 0, 0, 0] }, grid).figures;

    // its upkeep and output hold no electricity, which `power` says
    expect(mine(0).figures).toMatchObject({ power: -1, short: false, switched: { from: 2, to: 3 } });
    expect(mine(0).figures.upkeep).toStrictEqual({ credits: 3 });
    expect(plant).toMatchObject({ power: 3, switched: { from: 2, to: -1 } });
    expect(plant.output).toStrictEqual({});

    // its next level draws 2 more, on top of what is coming
    expect(mine(0).figures.upgrade?.grid).toStrictEqual({ from: 2, to: 1 });
    // off, it counts for nothing at any level; back on, it draws again
    expect(mine(SwitchedOff).figures).toMatchObject({ switched: { from: 2, to: 1 }, upgrade: { grid: undefined } });
    // unpaid, it draws nothing already
    expect(mine(Halted).figures.switched).toBeUndefined();
    // its ID is 0, the first of the only tile's
    expect(mine(0, { ...grid, short: [0] }).figures.short).toBe(true);
  });
});

describe("the settlement a tile goes with", () => {
  /** One of the viewer's settlements, on `tile`, with districts laid out on others. */
  const settled = (tile: number, name: string, districts: number[] = [], buildings: number[] = []): SettlementMeta => ({
    id: tile,
    name,
    holdings: holdingsOf({
      districts: districts.map((district) => ({ tile: district, turnsLeft: 0, turnsTotal: 0 })),
      buildings: buildings.map((id) => ({ id, changes: {} })),
    }),
  });
  const land: TestTile = { owner: VIEWER };
  const seat: TestTile = { owner: VIEWER, settlement: true };

  it("is the one on it, the one its district belongs to, or the one it lies next to", () => {
    const tiles = [seat, land, { owner: VIEWER, district: "laid out" as const }, land, land, land];
    // the row wraps around: the last tile is next to the first
    const world = worldOf(6, { settlements: [settled(0, "Landfall", [1])] }, tiles);
    expect(settlementGroundOf(world, 0)).toStrictEqual({ settlement: 0, name: "Landfall", as: "seat" });
    expect(settlementGroundOf(world, 1)).toStrictEqual({ settlement: 0, name: "Landfall", as: "district" });
    expect(settlementGroundOf(world, 5)).toStrictEqual({ settlement: 0, name: "Landfall", as: "land" });
    expect(settlementGroundOf(world, 3), "too far").toBeNull();
  });

  it("is one two tiles away too, once its districts go that far", () => {
    const tiles = [seat, land, land, land, land, land, land];
    const ground = (rings: number, index: number) =>
      settlementGroundOf(
        worldOf(7, { settlements: [settled(0, "Landfall")], districtOffers: [offerOf(0, [], { rings })] }, tiles),
        index,
      );
    expect(ground(1, 2)).toBeNull();
    expect(ground(2, 2)).toStrictEqual({ settlement: 0, name: "Landfall", as: "near" });
    expect(ground(2, 1)?.as).toBe("land");
    expect(ground(2, 3)).toBeNull();
  });

  it("is, of two next to it, the one the simulation gives what stands there to", () => {
    const row = (between: TestTile, second: SettlementMeta) =>
      worldOf(6, { settlements: [settled(0, "Landfall"), second] }, [seat, between, seat, land, land, land]);
    const mine: TestTile = { owner: VIEWER, deposit: ["metals", 2], building: [MINE, 1, 0, 0, 0] };

    expect(settlementGroundOf(row(land, settled(2, "Meridian")), 1)?.name, "the first of the two").toBe("Landfall");
    expect(settlementGroundOf(row(land, settled(2, "Meridian", [1])), 1)?.name, "its district").toBe("Meridian");
    expect(settlementGroundOf(row(mine, settled(2, "Meridian", [], [0])), 1)?.name, "its mine").toBe("Meridian");
  });

  it("is never a rival's, which is only named where it stands", () => {
    const rivals = { id: 0, name: "Meridian", holdings: null };
    const world = worldOf(4, { settlements: [rivals] }, [{ owner: RIVAL, settlement: true }, land, land, land]);
    expect(settlementGroundOf(world, 0)).toBeNull();
    expect(settlementGroundOf(world, 1)).toBeNull();
    const details = tileDetailsOf(world, 0);
    expect(details.settlement).toStrictEqual({ id: 0, name: "Meridian", stage: 0, capital: false });
    expect(slotFiguresOf(world, details, slotOf(details, VIEWER))).toStrictEqual({});
  });

  it("tells how long a district of its own still takes, and what the settlement itself comes to", () => {
    const landfall = settled(0, "Landfall");
    landfall.holdings!.districts = [{ tile: 1, turnsLeft: 2, turnsTotal: 3 }];
    const offer = offerOf(0, [2, 3]);
    const world = worldOf(
      4,
      { settlements: [landfall], districtOffers: [offer], grid: { ...NO_GRID, demand: 1, settlements: 1, dark: [0] } },
      [seat, { owner: VIEWER, district: "under way" }, land, land],
    );
    const at = (index: number) => {
      const details = tileDetailsOf(world, index);
      const slot = slotOf(details, VIEWER);
      return { slot, figures: slotFiguresOf(world, details, slot) };
    };
    // turn 5: this turn and the next
    expect(at(1)).toStrictEqual({ slot: { state: "laying", turnsLeft: 2, turnsTotal: 3 }, figures: { endsTurn: 6 } });
    expect(at(0).figures.holding).toMatchObject({
      own: { electricity: -1 },
      dark: true,
      nextDistrict: offer,
      people: { count: 0 },
      raise: { missing: 1000 },
    });
  });
});
