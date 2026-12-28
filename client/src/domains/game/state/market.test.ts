import { describe, expect, it } from "vitest";

// what the simulation is tested with too, in `wasm_bridge/src/core.rs`
import shared from "../../../../../wasm_bridge/tests/market_quotes.json";

import { RESOURCES, type ResourceStock, type StoredResource, isStored } from "../resources";
import type { Deal, MarketMeta } from "../session/protocol";
import { boundedLots, boundsOf, linesOf, marketOf, marketOfferFor, summaryOf, withLots } from "./market";
import { marketWith, worldOf } from "./testWorld";

type Rates = Partial<Record<StoredResource, number>>;

/** The stocks, `[quantity, net change]` or a quantity: nothing of what is not named. */
const stocksWith = (held: Partial<Record<StoredResource, number | [number, number]>>, limits: Deal = {}) =>
  Object.fromEntries(
    RESOURCES.filter(isStored).map((resource) => {
      const [quantity, net] = [held[resource] ?? 0].flat().concat(0) as [number, number];
      const change = { income: Math.max(net, 0), depletion: Math.max(-net, 0) };
      return [resource, { quantity, ...change, limit: limits[resource] ?? null }];
    }),
  ) as Record<StoredResource, ResourceStock>;

describe("a deal", () => {
  it.each(shared.cases)("comes to what the simulation makes it: $what", ({ rates, lots, cost, after }) => {
    const market: MarketMeta = {
      ...shared.market,
      goods: shared.market.goods.map((good) => {
        const resource = good.resource as StoredResource;
        return { ...good, resource, rate: (rates as Rates)[resource] ?? 1000, past: [], room: 0 };
      }),
    };
    const lines = linesOf(market, lots as Deal);
    expect(lines.reduce((total, line) => total + line.cost, 0)).toBe(cost);
    expect(Object.fromEntries(lines.map(({ resource, rate }) => [resource, rate]))).toStrictEqual(after);
  });

  it("is told good by good, with what it leaves", () => {
    const summary = summaryOf(marketWith(), { metals: 7, oil: -4 }, 300);
    expect(summary).toStrictEqual({
      lines: [
        { resource: "metals", lots: 7, amount: 70, cost: 385, rate: 1140 },
        { resource: "oil", lots: -4, amount: -20, cost: -39, rate: 920 },
      ],
      cost: 346,
      left: -46,
    });
    expect(summaryOf(marketWith(), {}, 300)).toStrictEqual({ lines: [], cost: 0, left: 300 });
  });

  it("goes no further than what is held, nor than there is room for", () => {
    const [, oil] = marketWith({ oil: { room: 23 } }).goods;
    expect(boundsOf(oil, 77)).toStrictEqual({ buy: 4, sell: 15 });
    expect([2, 9, -9, -40].map((lots) => boundedLots(oil, 77, lots))).toStrictEqual([2, 4, -9, -15]);
    expect(boundedLots(oil, 0, -3)).toBe(0);
  });

  it("holds none of a good rather than no lots of it", () => {
    expect(withLots({ metals: 2 }, "oil", -1)).toStrictEqual({ metals: 2, oil: -1 });
    expect(withLots({ metals: 2, oil: -1 }, "metals", 0)).toStrictEqual({ oil: -1 });
  });
});

describe("the market", () => {
  it("is the viewer's, where the scenario has one", () => {
    const market = marketWith();
    expect(marketOf(worldOf(1, { market }, [{}]).meta)).toStrictEqual(market);
    expect(marketOf(worldOf(1, {}, [{}]).meta)).toBeNull();
    expect(marketOf(null)).toBeNull();
  });
});

describe("what the market does for an order the stocks cannot pay", () => {
  const offer = (cost: Deal, stocks: ReturnType<typeof stocksWith>, market: MarketMeta | null = marketWith()) => {
    const offered = marketOfferFor(market, cost, stocks);
    return offered && { deal: offered.deal, cost: offered.cost, ready: offered.ready, turns: offered.turns };
  };

  it("buys the goods it lacks, by whole lots, with what the order leaves of the credits", () => {
    const mine = { credits: 200, metals: 100 };
    const bought = { deal: { metals: 7 }, cost: 385, turns: null as number | null };
    expect(offer(mine, stocksWith({ credits: 585, metals: 38 }))).toStrictEqual({ ...bought, ready: true });
    expect(offer(mine, stocksWith({ credits: 584, metals: 38 }))).toStrictEqual({ ...bought, ready: false });
    const armed = { credits: 100, small_arms: 150, vehicles: 1 };
    expect(offer(armed, stocksWith({ credits: 1000 }))).toMatchObject({ deal: { small_arms: 2, vehicles: 1 } });
  });

  it("says how much sooner it makes an order that is too dear yet", () => {
    const mine = { credits: 200, metals: 100 };
    // 50 turns of metals; in 10, 80 of them are missing, for 448 credits, and there are 648
    const early = stocksWith({ credits: [548, 10], metals: [0, 2] });
    expect(offer(mine, early)).toMatchObject({ ready: false, turns: 10 });
    // a turn or two away: no sooner with the market
    expect(offer(mine, stocksWith({ credits: [200, 10], metals: [80, 10] }))).toMatchObject({ turns: null });
    // and never, at this pace
    expect(offer(mine, stocksWith({ credits: 300, metals: 0 }))).toMatchObject({ ready: false, turns: null });
  });

  it("sells for the credits it lacks what takes the smallest share of what is left", () => {
    const road = { credits: 100, metals: 50 };
    // 80 credits: 30 of the 150 metals the road leaves, or 45 of the 60 oil
    const stocks = stocksWith({ credits: 20, metals: 200, oil: 60 });
    expect(offer(road, stocks)).toStrictEqual({ deal: { metals: -3 }, cost: -82, ready: true, turns: null });
    // the road takes most of the metals there are
    const few = stocksWith({ credits: 70, metals: 60, oil: 60 });
    expect(offer(road, few)).toMatchObject({ deal: { oil: -3 } });
    expect(offer(road, stocksWith({ credits: 20, metals: 60 }))).toBeNull();
  });

  it("looks through a whole pile of goods at once, and gives up when it is not worth enough", () => {
    const pile = stocksWith({ metals: 65_535 });
    // 40 lots down to a fifth of the price, then 6 credits for each of the others
    expect(offer({ credits: 3000 }, pile)).toMatchObject({ deal: { metals: -427 } });
    expect(offer({ credits: 1_000_000 }, pile)).toBeNull();
    // the most there can be of it, as fast
    const most = stocksWith({ metals: 4_294_967_295 });
    expect(offer({ credits: 1_000_000_443 }, most)).toMatchObject({ deal: { metals: -166_666_667 } });
    expect(offer({ credits: 4_000_000_000 }, most)).toBeNull();
  });

  it("has no part in what it does not trade, has no room for, or is not there for", () => {
    const stocks = stocksWith({ credits: 5000, oil: 97 }, { oil: 100 });
    expect(offer({ metals: 10 }, stocks)).not.toBeNull();
    expect(offer({ metals: 10 }, stocks, null)).toBeNull();
    expect(offer({ metals: 10, water: 5 }, stocks)).toBeNull();
    expect(offer({ oil: 120 }, stocks)).toBeNull();
    expect(offer({ oil: 99 }, stocks), "a lot of 5 makes it 102").toBeNull();
    expect(offer({ credits: 100 }, stocks), "nothing is missing").toBeNull();
  });
});
