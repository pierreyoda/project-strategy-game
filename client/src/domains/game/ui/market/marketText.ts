import type { ChartPoint } from "../../../../shared/ui/chart/frame";
import { formatChange, formatQuantity } from "../../resources";
import type { GoodMeta } from "../../session/protocol";
import { type DealLine, type MarketOffer, PRICE_TURNS, USUAL_RATE, priceAt } from "../../state/market";
import { amountText } from "../../state/stocks";

/** What the trading desk says, and what its charts are drawn from. */

/** How far a price is from what it usually is: "+6%", nothing when it is there. */
export const changeText = (rate: number): string => {
  const percent = Math.round((100 * (rate - USUAL_RATE)) / USUAL_RATE);
  return percent === 0 ? "" : `${formatChange(percent)}%`;
};

/** A line of a deal: "Buy 70 metals". */
export const lineText = ({ resource, amount }: DealLine): string =>
  `${amount > 0 ? "Buy" : "Sell"} ${amountText(resource, Math.abs(amount))}`;

/** What a good costs, usually, now and once a deal is made: what its chart shows. */
export const priceText = ({ lot, buy, rate }: GoodMeta, after: number | null): string => {
  const now = `usually ${formatQuantity(buy)}, now ${formatQuantity(priceAt(buy, rate))}`;
  const then = after === null ? "" : `, and ${formatQuantity(priceAt(buy, after))} after this deal`;
  return `Price to buy ${formatQuantity(lot)}, in credits: ${now}${then}.`;
};

/** Why a deal cannot be made for want of credits. */
export const shortText = (missing: number): string =>
  `You are ${formatQuantity(missing)} ${missing === 1 ? "credit" : "credits"} short. Sell something in the same deal, or buy less.`;

/** What an order that lacks something is offered: "Buy 70 metals". */
export const offerText = ({ lines }: MarketOffer): string =>
  lines.length === 1 ? lineText(lines[0]) : "Buy what is missing";

/** What taking an offer does for the order, or why it cannot be taken. */
export const offerNote = ({ cost, ready, turns }: MarketOffer, credits: number): string => {
  if (ready) {
    return cost > 0
      ? `Leaves ${formatQuantity(credits - cost)} credits, enough for this order.`
      : "Brings in enough credits for this order.";
  }
  return turns === null
    ? "There are not enough credits for that and for this order."
    : `The market brings it down to ${turns} ${turns === 1 ? "turn" : "turns"}.`;
};

/**
 * How many lots an amount typed in comes to, to the nearest one: above zero to buy, below to sell. None for
 * anything but a whole number.
 */
export const lotsTyped = (typed: string, lot: number): number => {
  // a minus sign as `formatChange` writes it, and thousands as it groups them
  const written = typed.replace(/[\s,]/g, "").replace("−", "-");
  // no -0, which a deal would hold as something other than none
  return /^[+-]?\d+$/.test(written) ? Math.round(Number(written) / lot) || 0 : 0;
};

/** Where a price was over the last turns, now being at 0: in thousandths of what it usually is. */
export const ratesOf = ({ past, rate }: GoodMeta): ChartPoint[] =>
  [...past, rate].map((y, index) => ({ x: index - past.length, y }));

/** From the first of the turns looked at to now. */
export const TURNS_SHOWN = [1 - PRICE_TURNS, 0] as const;

/** Where a price goes, at the least: around what it usually is, for a small change to look like one. */
export const AROUND_USUAL = [900, 1100] as const;

/**
 * The prices to tell of on an axis: the usual one, then the highest and the lowest, each unless it would crowd
 * those told before it.
 */
export const priceTicks = (prices: readonly number[], usual: number, [low, high]: readonly [number, number]) => {
  const apart = (high - low) / 4;
  return [Math.max(...prices), Math.min(...prices)]
    .reduce(
      (told, price) => (told.every((other) => Math.abs(price - other) >= apart) ? [...told, price] : told),
      [usual],
    )
    .map((y) => ({ y, text: formatQuantity(Math.round(y)) }));
};

/** When a turn looked at was, now being at 0. */
export const whenText = (turn: number): string =>
  turn === 0 ? "Now" : turn > 0 ? "After this deal" : `${-turn} ${turn === -1 ? "turn" : "turns"} ago`;
