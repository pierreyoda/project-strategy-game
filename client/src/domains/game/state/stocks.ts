import {
  RESOURCES,
  RESOURCE_NAMES,
  type ResourceStock,
  type StoredResource,
  formatQuantity,
  isStored,
} from "../resources";
import type { ProjectionMeta, ResourceAmounts } from "../session/protocol";

/**
 * The viewer's stockpiles, every resource a nation stores in: what core forecasts the next turn gains and loses of
 * each - buildings and divisions included - is taken as is, so the toolbar's figure is the change the
 * turn makes. A resource the projection leaves out is held at 0 and does not change.
 */
export const stocksOf = (meta: ProjectionMeta | null, viewer: number): Record<StoredResource, ResourceStock> => {
  const stocks = Object.fromEntries(
    RESOURCES.filter(isStored).map((resource) => [resource, { quantity: 0, income: 0, depletion: 0, limit: null }]),
  ) as Record<StoredResource, ResourceStock>;
  const nation = meta?.nations.find(({ id }) => id === viewer);
  for (const { resource, quantity, income, depletion, limit } of nation?.resources ?? []) {
    stocks[resource] = { quantity, income, depletion, limit };
  }
  return stocks;
};

/** Quantities in words, one by one: "7 small arms", or "7 more small arms". */
export const amountTexts = (amounts: ResourceAmounts, more: "" | "more " = ""): string[] =>
  RESOURCES.flatMap((resource) => {
    const amount = amounts[resource] ?? 0;
    return amount > 0 ? [`${formatQuantity(amount)} ${more}${RESOURCE_NAMES[resource].toLowerCase()}`] : [];
  });

const listed = new Intl.ListFormat("en", { type: "conjunction" });

/** What the stocks lack to pay for something, nothing when they can. */
export const lackingOf = (
  cost: ResourceAmounts,
  stocks: Record<StoredResource, ResourceStock>,
): Partial<Record<StoredResource, number>> =>
  Object.fromEntries(
    RESOURCES.filter(isStored).flatMap((resource) => {
      const lacking = (cost[resource] ?? 0) - stocks[resource].quantity;
      return lacking > 0 ? [[resource, lacking]] : [];
    }),
  );

/** Why something cannot be paid for: "It takes 5 more metals"; `null` when it can. */
export const lackingText = (lacking: ResourceAmounts): string | null => {
  const missing = amountTexts(lacking, "more ");
  return missing.length > 0 ? `It takes ${listed.format(missing)}` : null;
};

/** What of some goods the stocks have room for now, like `storage::take_in` in the `core` crate. */
export const fittingOf = (
  goods: ResourceAmounts,
  stocks: Record<StoredResource, ResourceStock>,
): Partial<Record<StoredResource, number>> =>
  Object.fromEntries(
    RESOURCES.filter(isStored).flatMap((resource) => {
      const { quantity, limit } = stocks[resource];
      const room = limit === null ? Infinity : Math.max(limit - quantity, 0);
      const fits = Math.min(goods[resource] ?? 0, room);
      return fits > 0 ? [[resource, fits]] : [];
    }),
  );
