import { coordSimplex, decrossTwoLayer, graphStratify, layeringSimplex, sugiyama } from "d3-dag";
import { curveBumpX, line } from "d3-shape";

import type { TechnologyMeta } from "../../session/protocol";

/** What the tree is drawn from: nothing else of a technology moves its card. */
export type TreeNode = Pick<TechnologyMeta, "id" | "tier" | "needs">;

/** The size of a card, and the room between two: from one column to the next, and one under the other. */
export type CardSize = { width: number; height: number; across: number; down: number };

export type TreeLayout = {
  width: number;
  height: number;
  /** Where the cards of each tier start, from the left. */
  columns: { tier: number; x: number }[];
  /** Where each card's top left corner is, column by column and from the top: the order the keyboard goes in. */
  cards: { id: string; x: number; y: number }[];
  /** From what is needed to what needs it, as the path of an SVG. */
  links: { from: string; to: string; path: string; points: [x: number, y: number][] }[];
};

const pathThrough = line().curve(curveBumpX);

/**
 * Lay the technologies out from left to right, those of a tier in a column. The scenario's tiers are the columns:
 * d3-dag puts each of them in the order that crosses the fewest links, and keeps these short.
 */
export const layoutTree = (
  technologies: readonly TreeNode[],
  { width, height, across, down }: CardSize,
): TreeLayout => {
  if (technologies.length === 0) {
    return { width: 0, height: 0, columns: [], cards: [], links: [] };
  }
  const graph = graphStratify().parentIds(({ needs }: TreeNode) => needs)([...technologies]);
  // d3-dag lays its graphs out from the top down: its x is our y
  sugiyama()
    .layering(layeringSimplex().rank(({ data }: { data: TreeNode }) => data.tier))
    .decross(decrossTwoLayer())
    .coord(coordSimplex())
    .nodeSize([height, width])
    .gap([down, across])(graph);

  const nodes = [...graph.nodes()];
  const top = Math.min(...nodes.map(({ x }) => x)) - height / 2;
  const left = Math.min(...nodes.map(({ y }) => y)) - width / 2;
  const cards = nodes
    .map(({ data, x, y }) => ({
      id: data.id,
      tier: data.tier,
      x: Math.round(y - width / 2 - left),
      y: Math.round(x - height / 2 - top),
    }))
    .sort((one, other) => one.x - other.x || one.y - other.y);
  const links = [...graph.links()].map(({ source, target, points }) => {
    const through: [number, number][] = [
      [source.y + width / 2, source.x],
      // a long link crosses the columns on its way flat, between two of their cards
      ...points.slice(1, -1).flatMap(([x, y]): [number, number][] => [
        [y - width / 2, x],
        [y + width / 2, x],
      ]),
      [target.y - width / 2, target.x],
    ];
    const placed = through.map(([x, y]): [number, number] => [x - left, y - top]);
    return { from: source.data.id, to: target.data.id, path: pathThrough(placed) ?? "", points: placed };
  });
  return {
    width: Math.max(...cards.map(({ x }) => x)) + width,
    height: Math.max(...cards.map(({ y }) => y)) + height,
    columns: [...new Map(cards.map(({ tier, x }) => [tier, x]))].map(([tier, x]) => ({ tier, x })),
    cards: cards.map(({ id, x, y }) => ({ id, x, y })),
    links,
  };
};
