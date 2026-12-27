import { describe, expect, it } from "vitest";

import { linesOf } from "../../state/market";
import { marketWith } from "../../state/testWorld";
import { changeText, lineText, lotsTyped, priceText, priceTicks, ratesOf, shortText, whenText } from "./marketText";

const goodOf = (resource: string, market = marketWith()) => market.goods.find((good) => good.resource === resource)!;

describe("what the trading desk says", () => {
  it("tells how far a price is from what it usually is, and nothing when it is there", () => {
    expect([1000, 1060, 940, 1004, 3000].map(changeText)).toStrictEqual(["", "+6%", "−6%", "", "+200%"]);
  });

  it("puts a deal in words, a single vehicle included", () => {
    expect(linesOf(marketWith(), { metals: 7, oil: -4, vehicles: 1 }).map(lineText)).toStrictEqual([
      "Buy 70 metals",
      "Sell 20 oil",
      "Buy 1 vehicle",
    ]);
  });

  it("tells where a price is, and where a deal would leave it", () => {
    const metals = goodOf("metals", marketWith({ metals: { rate: 1060 } }));
    expect(priceText(metals, null)).toBe("Price to buy 10, in credits: usually 52, now 55.");
    expect(priceText(metals, 1200)).toBe("Price to buy 10, in credits: usually 52, now 55, and 62 after this deal.");
  });

  it("tells how many credits a deal lacks", () => {
    expect(shortText(1204)).toContain("You are 1,204 credits short.");
    expect(shortText(1)).toContain("You are 1 credit short.");
  });

  it("tells when a turn was", () => {
    expect([-29, -1, 0, 3].map(whenText)).toStrictEqual(["29 turns ago", "1 turn ago", "Now", "After this deal"]);
  });
});

describe("an amount typed in", () => {
  it("comes to the nearest lot, to buy or to sell", () => {
    expect(lotsTyped("70", 10)).toBe(7);
    expect(lotsTyped(" +74 ", 10)).toBe(7);
    expect(lotsTyped("-20", 5)).toBe(-4);
    expect(lotsTyped("−1,200", 100)).toBe(-12);
    expect(lotsTyped("-1", 10)).toStrictEqual(0);
  });

  it("is none when it is no whole number", () => {
    expect(["", "metals", "1.5", "+", "3e2"].map((typed) => lotsTyped(typed, 10))).toStrictEqual(Array(5).fill(0));
  });
});

describe("the chart of a price", () => {
  it("ends now, however many turns there are to look back on", () => {
    expect(ratesOf(goodOf("oil"))).toStrictEqual([{ x: 0, y: 1000 }]);
    expect(ratesOf(goodOf("oil", marketWith({ oil: { past: [1000, 1080], rate: 1076 } })))).toStrictEqual([
      { x: -2, y: 1000 },
      { x: -1, y: 1080 },
      { x: 0, y: 1076 },
    ]);
  });

  it("tells of the farthest prices only where they crowd neither the usual one nor each other", () => {
    expect(
      priceTicks([62.4], 52, [46.8, 62.4]).map(({ text }) => text),
      "a single price",
    ).toStrictEqual(["52", "62"]);
    expect(priceTicks([62.4, 60.3], 52, [46.8, 62.4]).map(({ text }) => text)).toStrictEqual(["52", "62"]);
    expect(priceTicks([70, 40], 52, [40, 70]).map(({ text }) => text)).toStrictEqual(["52", "70", "40"]);
    expect(priceTicks([52, 70], 52, [46, 72]).map(({ text }) => text)).toStrictEqual(["52", "70"]);
    expect(priceTicks([50, 55], 52, [46, 58]).map(({ text }) => text)).toStrictEqual(["52", "55"]);
    expect(priceTicks([52, 53], 52, [46, 58]).map(({ text }) => text)).toStrictEqual(["52"]);
  });
});
