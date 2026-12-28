import { RESOURCES, type ResourceStock, type StoredResource, isStored, netIncome } from "../resources";
import type { Deal, GoodMeta, MarketMeta, ProjectionMeta, ResourceAmounts } from "../session/protocol";
import { lackingOf, turnsToPay } from "./stocks";

/*
 * What the market makes of a deal as it is made up, before it is ordered. The simulation has the last word, and
 * makes the very same of it: see `simulation/market.rs` in the `core` crate, and the cases both are tested with.
 */

type Stocks = Record<StoredResource, ResourceStock>;

/** The market as the viewer has it; `null` when the scenario has none. */
export const marketOf = (meta: ProjectionMeta | null): MarketMeta | null =>
  meta?.nations.find(({ id }) => id === meta.viewer)?.market ?? null;

/** The key opening the trading desk and closing it, as its tooltip shows it. */
export const MARKET_HOTKEY = "M";

/** Whether a key press is the desk's: read as `isRoadKey` reads the road tool's. */
export const isMarketKey = (event: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey">): boolean =>
  !event.ctrlKey && !event.metaKey && !event.altKey && event.key.toUpperCase() === MARKET_HOTKEY;

/** How many turns of a price there are to look at, like `TURNS_KEPT` in the `core` crate: this one is the last. */
export const PRICE_TURNS = 30;

/** Where a price usually is, in thousandths of itself. */
export const USUAL_RATE = 1000;

/** What usually costs `price`, at a rate: to the nearest credit, a half going up. */
export const priceAt = (price: number, rate: number): number => Math.floor((price * rate + 500) / 1000);

/** What a deal comes to for one of its goods. */
export type DealLine = {
  resource: StoredResource;
  lots: number;
  /** How much of it changes hands: above zero what is bought, below what is sold. */
  amount: number;
  /** In credits: above zero what it costs, below what it brings in. */
  cost: number;
  /** Where it leaves the price of the good. */
  rate: number;
};

/** Lots of a good that all go at one price, and where they leave its rate. */
type Batch = { lots: number; price: number; rate: number };

/**
 * What a good goes at, lot after lot, each moving the price of the next: bought with a `way` of 1, sold with -1.
 * Once the price goes no further, the last batch is of all the others, however many they are.
 */
function* batchesOf({ step, lowest, highest }: MarketMeta, good: GoodMeta, way: number): Generator<Batch> {
  let { rate } = good;
  for (;;) {
    const price = way > 0 ? priceAt(good.buy, rate) : priceAt(good.sell, rate);
    const next = Math.min(Math.max(rate + way * step, lowest), highest);
    if (next === rate) {
      yield { lots: Infinity, price, rate };
      return;
    }
    rate = next;
    yield { lots: 1, price, rate };
  }
}

/** What so many lots of a good come to: at least one. */
const lineOf = (market: MarketMeta, good: GoodMeta, lots: number): DealLine => {
  const way = Math.sign(lots);
  let left = Math.abs(lots);
  let [cost, rate] = [0, good.rate];
  for (const batch of batchesOf(market, good, way)) {
    const taken = Math.min(batch.lots, left);
    cost += way * taken * batch.price;
    rate = batch.rate;
    left -= taken;
    if (left === 0) {
      break;
    }
  }
  return { resource: good.resource, lots, amount: lots * good.lot, cost, rate };
};

/** The fewest lots of a good to sell for so many credits: `Infinity` when no number of them would do. */
const lotsToEarn = (market: MarketMeta, good: GoodMeta, credits: number): number => {
  let [sold, left] = [0, credits];
  for (const { lots, price } of batchesOf(market, good, -1)) {
    if (left <= lots * price) {
      return sold + Math.ceil(left / price);
    }
    sold += lots;
    left -= lots * price;
  }
  return Infinity;
};

/** What a deal comes to, good by good. */
export const linesOf = (market: MarketMeta, deal: Deal): DealLine[] =>
  market.goods.flatMap((good) => {
    const lots = deal[good.resource] ?? 0;
    return lots === 0 ? [] : [lineOf(market, good, lots)];
  });

const costOf = (lines: readonly DealLine[]): number => lines.reduce((total, { cost }) => total + cost, 0);

/** How many lots of a good can be bought for the room there is, and sold out of what is held. */
export const boundsOf = ({ lot, room }: GoodMeta, held: number): { buy: number; sell: number } => ({
  buy: Math.floor(room / lot),
  sell: Math.floor(held / lot),
});

/** `lots` of a good, or as many as there is room for or as are held. */
export const boundedLots = (good: GoodMeta, held: number, lots: number): number => {
  const { buy, sell } = boundsOf(good, held);
  // no -0, which a deal would hold as something other than none
  return Math.min(Math.max(lots, -sell), buy) || 0;
};

/** A deal with so many lots of a good in it: none, and the good is out of it. */
export const withLots = (deal: Deal, resource: StoredResource, lots: number): Deal => {
  const changed = { ...deal, [resource]: lots };
  if (lots === 0) {
    delete changed[resource];
  }
  return changed;
};

/** What of a deal made up earlier can still be made, with what is held and the room there is now. */
export const dealWithin = (market: MarketMeta | null, deal: Deal, stocks: Stocks): Deal =>
  (market?.goods ?? []).reduce<Deal>(
    (kept, good) =>
      withLots(kept, good.resource, boundedLots(good, stocks[good.resource].quantity, deal[good.resource] ?? 0)),
    {},
  );

/** A deal as it stands, for the desk to show: what it comes to, and what it leaves. */
export type DealSummary = {
  lines: DealLine[];
  /** In credits: above zero what it costs, below what it brings in. */
  cost: number;
  /** The credits it leaves; below zero, those it lacks. */
  left: number;
};

export const summaryOf = (market: MarketMeta, deal: Deal, credits: number): DealSummary => {
  const lines = linesOf(market, deal);
  const cost = costOf(lines);
  return { lines, cost, left: credits - cost };
};

/** A way out of what an order lacks, at the market. */
export type MarketOffer = {
  deal: Deal;
  lines: DealLine[];
  cost: number;
  /** Whether the deal can be made now, and leave enough for the order. */
  ready: boolean;
  /**
   * When it cannot yet, how many turns from now it could at today's prices: `null` when that is no sooner than
   * without the market.
   */
  turns: number | null;
};

/** How far ahead an offer looks: anything later is as good as never. */
const FARTHEST = 200;

/** The lots that make up for what is missing of some goods; `null` when the market does not trade one of them, or
 * there is no room for as much. */
const lotsFor = (market: MarketMeta, stocks: Stocks, missing: ResourceAmounts): Deal | null => {
  const deal: Deal = {};
  for (const resource of RESOURCES.filter(isStored)) {
    const amount = missing[resource] ?? 0;
    if (amount <= 0) {
      continue;
    }
    const good = market.goods.find((traded) => traded.resource === resource);
    const lots = good ? Math.ceil(amount / good.lot) : 0;
    const { quantity, limit } = stocks[resource];
    if (!good || (limit !== null && quantity + lots * good.lot > limit)) {
      return null;
    }
    deal[resource] = lots;
  }
  return deal;
};

/** The stocks so many turns from now, each changing as the next turn is forecast to change it. */
const stocksIn = (stocks: Stocks, turns: number): Stocks =>
  Object.fromEntries(
    Object.entries(stocks).map(([resource, stock]) => {
      const quantity = Math.max(stock.quantity + turns * netIncome(stock), 0);
      return [resource, { ...stock, quantity: Math.min(quantity, stock.limit ?? Infinity) }];
    }),
  ) as Stocks;

/** What buying the goods an order lacks comes to; `null` when the market has no part in it. */
const purchaseFor = (market: MarketMeta, cost: ResourceAmounts, stocks: Stocks) => {
  const missing = Object.fromEntries(
    lackingOf(cost, stocks).flatMap((lack) => (lack.resource === "credits" ? [] : [[lack.resource, lack.missing]])),
  ) as ResourceAmounts;
  const deal = lotsFor(market, stocks, missing);
  if (!deal) {
    return null;
  }
  const lines = linesOf(market, deal);
  const price = costOf(lines);
  return { deal, lines, cost: price, ready: price + (cost.credits ?? 0) <= stocks.credits.quantity };
};

/** The one good to sell for the credits an order lacks: the one that takes the smallest share of what the order
 * leaves of it. `null` when none would do. */
const saleFor = (market: MarketMeta, cost: ResourceAmounts, stocks: Stocks, credits: number): MarketOffer | null => {
  let best: { good: GoodMeta; lots: number; share: number } | null = null;
  for (const good of market.goods) {
    const spare = stocks[good.resource].quantity - (cost[good.resource] ?? 0);
    const lots = lotsToEarn(market, good, credits);
    const share = (lots * good.lot) / spare;
    if (lots * good.lot <= spare && (!best || share < best.share)) {
      best = { good, lots, share };
    }
  }
  if (!best) {
    return null;
  }
  const line = lineOf(market, best.good, -best.lots);
  return { deal: { [line.resource]: line.lots }, lines: [line], cost: line.cost, ready: true, turns: null };
};

/**
 * What the market can do for an order the stocks cannot pay: buy the goods it lacks or, when it only lacks
 * credits, sell one there is to spare. `null` when it can do nothing.
 */
export const marketOfferFor = (
  market: MarketMeta | null,
  cost: ResourceAmounts,
  stocks: Stocks,
): MarketOffer | null => {
  const lacking = lackingOf(cost, stocks);
  if (!market || lacking.length === 0 || lacking.some(({ noRoom }) => noRoom)) {
    return null;
  }
  if (lacking.every(({ resource }) => resource === "credits")) {
    return saleFor(market, cost, stocks, lacking[0].missing);
  }
  const now = purchaseFor(market, cost, stocks);
  if (!now) {
    return null;
  }
  if (now.ready) {
    return { ...now, turns: null };
  }
  const wait = turnsToPay(lacking) ?? FARTHEST;
  for (let turns = 1; turns < Math.min(wait, FARTHEST); turns++) {
    if (purchaseFor(market, cost, stocksIn(stocks, turns))?.ready) {
      return { ...now, turns };
    }
  }
  return { ...now, turns: null };
};
