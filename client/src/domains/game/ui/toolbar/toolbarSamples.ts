import { type ResourceStock, type StoredResource } from "../../resources";
import type { GridMeta } from "../../session/protocol";
import type { NationPeople } from "../../state/people";
export const midGame: Record<StoredResource, ResourceStock> = {
  credits: { quantity: 1240, income: 52, depletion: 14, limit: null },
  water: { quantity: 860, income: 20, depletion: 8, limit: null },
  food: { quantity: 512, income: 30, depletion: 36, limit: null },
  metals: { quantity: 96, income: 3, depletion: 5, limit: null },
  oil: { quantity: 54, income: 5, depletion: 0, limit: 100 },
  uranium: { quantity: 7, income: 1, depletion: 0, limit: null },
  small_arms: { quantity: 4800, income: 300, depletion: 0, limit: 6000 },
  vehicles: { quantity: 12, income: 1, depletion: 0, limit: 60 },
};
export const midGameGrid: GridMeta = { supply: 18, demand: 15, settlements: 4, coming: -2, short: [], dark: [] };

export const midGamePeople: NationPeople = {
  count: 5120,
  change: 151,
  housing: 6500,
  changes: { credits: 12, food: -6, water: -3 },
  wants: ["food"],
  settlements: [
    { id: 0, name: "Landfall", count: 3796, change: 151 },
    { id: 1, name: "Outreach", count: 1324, change: 0 },
  ],
};
