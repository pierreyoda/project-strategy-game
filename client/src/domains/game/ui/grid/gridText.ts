import {
  type HeldResource,
  type ResourceStock,
  type StoredResource,
  formatChange,
  formatQuantity,
} from "../../resources";
import type { GridMeta } from "../../session/protocol";
import { type GridEffect, balanceOf } from "../../state/grid";

/** The balance in words: "3 to spare", "2 short". */
export const balanceText = (grid: GridMeta): string => {
  const balance = balanceOf(grid);
  if (balance === 0) {
    return "none to spare";
  }
  return balance > 0 ? `${formatQuantity(balance)} to spare` : `${formatQuantity(-balance)} short`;
};

/** What an order does to the balance: "+2 → −1". */
export const effectText = ({ from, to }: GridEffect): string => `${formatChange(from)} → ${formatChange(to)}`;

/** What a nation has of a resource, beside the title of its card: a stock, or electricity's balance. */
export const heldText = (
  resource: HeldResource,
  stocks: Record<StoredResource, ResourceStock>,
  grid: GridMeta,
): string => {
  if (resource === "electricity") {
    return balanceText(grid);
  }
  const { quantity, limit } = stocks[resource];
  const held = formatQuantity(quantity);
  if (limit === null) {
    return `${held} stored`;
  }
  // more than fits is kept, by a silo that takes nothing more in
  return quantity > limit
    ? `${held} stored, room for ${formatQuantity(limit)}`
    : `${held} of ${formatQuantity(limit)} stored`;
};

/** `count` of them, named: "a building", "3 buildings". */
export const counted = (count: number, one: string): string => (count === 1 ? `a ${one}` : `${count} ${one}s`);
