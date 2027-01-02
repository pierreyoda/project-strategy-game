import { describe, expect, it } from "vitest";

import { TECHNOLOGIES } from "../../state/testWorld";
import { technologies } from "./researchSamples";
import { type CardSize, layoutTree } from "./treeLayout";

const SIZES: CardSize[] = [
  { width: 232, height: 64, across: 47, down: 12 },
  { width: 176, height: 56, across: 34, down: 10 },
];

describe("the layout of the tree", () => {
  it.each(SIZES)("puts each tier in a column of its own, wide as $width, with no card over another", (size) => {
    const { cards, columns, width, height } = layoutTree(technologies, size);
    expect(columns).toStrictEqual(
      [1, 2, 3, 4, 5, 6, 7, 8].map((tier) => ({ tier, x: (tier - 1) * (size.width + size.across) })),
    );
    expect(width).toBe(8 * size.width + 7 * size.across);
    for (const { id, x, y } of cards) {
      const { tier } = technologies.find((technology) => technology.id === id)!;
      expect(x).toBe(columns[tier - 1].x);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y + size.height).toBeLessThanOrEqual(height);
    }
    for (const [index, card] of cards.entries()) {
      const under = cards[index + 1];
      if (under?.x === card.x) {
        expect(under.y - card.y).toBeGreaterThanOrEqual(size.height + size.down - 1);
      }
    }
  });

  it.each(SIZES)("draws a link for each need, and none behind a card wide as $width", (size) => {
    const { cards, links } = layoutTree(technologies, size);
    expect(links).toHaveLength(technologies.reduce((count, { needs }) => count + needs.length, 0));
    const behind = links.flatMap(({ from, to, points }) =>
      points.slice(1).flatMap(([x, y], index) => {
        const [before, height] = points[index];
        return (
          cards
            .filter((card) => card.id !== from && card.id !== to)
            // across a column, a link is flat; between two, there is no card
            .filter((card) => Math.min(before, x) < card.x + size.width - 1 && Math.max(before, x) > card.x + 1)
            .filter((card) => Math.max(y, height) > card.y && Math.min(y, height) < card.y + size.height)
            .map((card) => `${from} to ${to} behind ${card.id}`)
        );
      }),
    );
    expect(behind).toStrictEqual([]);
  });

  it("takes whatever a scenario defines: a tier left empty, technologies nothing leads to, and none at all", () => {
    const sparse = TECHNOLOGIES.map((technology) => ({ ...technology, tier: technology.tier * 2 }));
    const alone = { id: "alone", tier: 6, needs: [] };
    const { columns, cards } = layoutTree([...sparse, alone], SIZES[0]);
    expect(columns.map(({ tier }) => tier)).toStrictEqual([2, 4, 6]);
    expect(cards).toHaveLength(TECHNOLOGIES.length + 1);
    expect(layoutTree([], SIZES[0]).cards).toStrictEqual([]);
  });
});
