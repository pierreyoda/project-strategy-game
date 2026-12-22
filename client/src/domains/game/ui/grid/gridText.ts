import { type Resource, type ResourceStock, type StoredResource, formatChange, formatQuantity } from "../../resources";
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
export const heldText = (resource: Resource, stocks: Record<StoredResource, ResourceStock>, grid: GridMeta): string =>
  resource === "electricity" ? balanceText(grid) : `${formatQuantity(stocks[resource].quantity)} stored`;

/** `count` of them, named: "a building", "3 buildings". */
export const counted = (count: number, one: string): string => (count === 1 ? `a ${one}` : `${count} ${one}s`);
