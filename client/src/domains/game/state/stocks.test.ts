import { describe, expect, it } from "vitest";

import { netIncome } from "../resources";
import type { ProjectionMeta, ResourceAmounts } from "../session/protocol";
import { fittingOf, lackingOf, shortfallText, stocksOf, turnsToPay } from "./stocks";

/** A projection's meta: the viewer, nation 0, holding `resources`, and a rival whose stockpiles are not shown. */
const meta = (resources: ProjectionMeta["nations"][number]["resources"]) =>
  ({
    nations: [
      { id: 0, name: "Viewer", resources },
      { id: 1, name: "Rival", resources: [] },
    ],
  }) as unknown as ProjectionMeta;

describe("the viewer's stocks", () => {
  it("take the turn's forecast as it comes, buildings and all", () => {
    // +2 water of income and +3 from a pump; 12 credits of income, 1 of a pump's upkeep
    const stocks = stocksOf(
      meta([
        { resource: "water", quantity: 40, income: 5, depletion: 0, limit: null },
        { resource: "credits", quantity: 100, income: 12, depletion: 1, limit: null },
      ]),
      0,
    );
    expect(stocks.water).toStrictEqual({ quantity: 40, income: 5, depletion: 0, limit: null });
    expect(netIncome(stocks.credits)).toBe(11);
  });

  it("hold every resource but electricity, at nothing where the projection says nothing", () => {
    const stocks = stocksOf(meta([{ resource: "metals", quantity: 8, income: 4, depletion: 0, limit: null }]), 0);
    const stored = ["credits", "water", "food", "metals", "oil", "uranium", "small_arms", "vehicles"];
    expect(Object.keys(stocks)).toStrictEqual(stored);
    expect(stocks.uranium).toStrictEqual({ quantity: 0, income: 0, depletion: 0, limit: null });
  });

  it("say how much there is room for, where there is a limit", () => {
    const stocks = stocksOf(meta([{ resource: "oil", quantity: 100, income: 0, depletion: 0, limit: 250 }]), 0);
    expect(stocks.oil.limit).toBe(250);
    expect(stocks.credits.limit).toBeNull();
  });

  it("are empty before a game, and for a viewer that is not a nation", () => {
    expect(netIncome(stocksOf(null, 0).credits)).toBe(0);
    expect(
      stocksOf(meta([{ resource: "food", quantity: 3, income: 1, depletion: 0, limit: null }]), 7).food.quantity,
    ).toBe(0);
  });
});

describe("what the stocks can pay for, and take in", () => {
  const stocks = stocksOf(
    meta([
      { resource: "credits", quantity: 100, income: 0, depletion: 0, limit: null },
      { resource: "small_arms", quantity: 35, income: 0, depletion: 0, limit: 40 },
      { resource: "vehicles", quantity: 45, income: 0, depletion: 0, limit: 30 },
    ]),
    0,
  );

  it("is short of what they hold too little of", () => {
    const lacking = lackingOf({ credits: 165, small_arms: 40, vehicles: 15 }, stocks);
    expect(lacking.map(shortfallText)).toStrictEqual(["65 more credits", "5 more small arms"]);
    expect(lackingOf({ credits: 100 }, stocks)).toStrictEqual([]);
  });

  it("is so many turns away, each bringing in what the next one does", () => {
    const growing = stocksOf(
      meta([
        { resource: "credits", quantity: 100, income: 25, depletion: 5, limit: null },
        { resource: "metals", quantity: 40, income: 3, depletion: 3, limit: null },
        { resource: "oil", quantity: 90, income: 10, depletion: 0, limit: 100 },
      ]),
      0,
    );
    const turns = (cost: ResourceAmounts) => lackingOf(cost, growing).map(({ turns, noRoom }) => [turns, noRoom]);
    // 20 a turn: to the last credit, and one more
    expect(turns({ credits: 140 })).toStrictEqual([[2, false]]);
    expect(turns({ credits: 141 })).toStrictEqual([[3, false]]);
    // what comes in goes out again
    expect(turns({ metals: 41 })).toStrictEqual([[null, false]]);
    // up to what there is room for, and never past it
    expect(turns({ oil: 100 })).toStrictEqual([[1, false]]);
    expect(turns({ oil: 101 })).toStrictEqual([[null, true]]);

    expect(turnsToPay(lackingOf({ credits: 200, oil: 100 }, growing)), "the longest of them").toBe(5);
    expect(turnsToPay(lackingOf({ credits: 200, metals: 41 }, growing))).toBeNull();
  });

  it("has room up to the limit, and none above it", () => {
    expect(fittingOf({ small_arms: 7, vehicles: 7 }, stocks)).toStrictEqual({ small_arms: 5 });
    expect(fittingOf({ metals: 50 }, stocks)).toStrictEqual({ metals: 50 });
  });
});
