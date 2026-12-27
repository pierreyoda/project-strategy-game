import {
  RESOURCES,
  RESOURCE_NAMES,
  type Resource,
  type ResourceStock,
  type StoredResource,
  formatQuantity,
  isStored,
  netIncome,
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

/** What so much of a resource is called: the vehicles alone are counted one by one. */
const nounOf = (resource: Resource, amount: number): string =>
  resource === "vehicles" && amount === 1 ? "vehicle" : RESOURCE_NAMES[resource].toLowerCase();

/** A quantity in words: "7 small arms". */
export const amountText = (resource: Resource, amount: number): string =>
  `${formatQuantity(amount)} ${nounOf(resource, amount)}`;

/** Quantities in words, one by one. */
export const amountTexts = (amounts: ResourceAmounts): string[] =>
  RESOURCES.flatMap((resource) => {
    const amount = amounts[resource] ?? 0;
    return amount > 0 ? [amountText(resource, amount)] : [];
  });

/** What the stocks lack of a resource to pay for something. */
export type Shortfall = {
  resource: StoredResource;
  /** How much more of it that takes. */
  missing: number;
  /**
   * How many turns from now there is enough, with each changing the stock as the next one is forecast to; `null`
   * when there never is, at that pace.
   */
  turns: number | null;
  /** Whether that is more than there is room for, whatever comes in. */
  noRoom: boolean;
};

/** What the stocks lack to pay for something, resource by resource: nothing when they can. */
export const lackingOf = (cost: ResourceAmounts, stocks: Record<StoredResource, ResourceStock>): Shortfall[] =>
  RESOURCES.filter(isStored).flatMap((resource) => {
    const stock = stocks[resource];
    const asked = cost[resource] ?? 0;
    const missing = asked - stock.quantity;
    if (missing <= 0) {
      return [];
    }
    const noRoom = stock.limit !== null && asked > stock.limit;
    const net = netIncome(stock);
    return [{ resource, missing, turns: noRoom || net <= 0 ? null : Math.ceil(missing / net), noRoom }];
  });

/** How many turns from now there is enough of all that is lacking, `null` when some of it never comes. */
export const turnsToPay = (lacking: readonly Shortfall[]): number | null =>
  lacking.reduce<number | null>(
    (most, { turns }) => (most === null || turns === null ? null : Math.max(most, turns)),
    0,
  );

/** What is lacking of a resource, in words: "5 more small arms". */
export const shortfallText = ({ resource, missing }: Shortfall): string =>
  `${formatQuantity(missing)} more ${nounOf(resource, missing)}`;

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
