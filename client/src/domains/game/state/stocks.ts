import { RESOURCES, type ResourceStock, type StoredResource, isStored } from "../resources";
import type { ProjectionMeta } from "../session/protocol";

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
