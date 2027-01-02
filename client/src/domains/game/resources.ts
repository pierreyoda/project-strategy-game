/** Resources, mirroring `Resource` in the `core` crate, in the same order. Their icons share their names. */
export const RESOURCES = [
  "credits",
  "water",
  "food",
  "electricity",
  "metals",
  "oil",
  "uranium",
  "small_arms",
  "vehicles",
  "research",
] as const;
export type Resource = (typeof RESOURCES)[number];

/** Those divisions are raised with, which the toolbar sets apart. */
export const EQUIPMENT: readonly Resource[] = ["small_arms", "vehicles"];

/**
 * The resources a nation piles up, like `Resource::is_stored` in the `core` crate: all but electricity, which is a
 * balance struck every turn (see `state/grid.ts`), and research, which goes into technologies as it is made
 * (see `state/research.ts`).
 */
export type StoredResource = Exclude<Resource, "electricity" | "research">;
export const isStored = (resource: Resource): resource is StoredResource =>
  resource !== "electricity" && resource !== "research";

/**
 * What a nation has so much of, a stock or a balance: all but research, which its technologies take in and which has a
 * screen of its own.
 */
export type HeldResource = Exclude<Resource, "research">;
export const HELD_RESOURCES = RESOURCES.filter((resource): resource is HeldResource => resource !== "research");

export const RESOURCE_NAMES: Record<Resource, string> = {
  credits: "Credits",
  water: "Water",
  food: "Food",
  electricity: "Electricity",
  metals: "Metals",
  oil: "Oil",
  uranium: "Uranium",
  small_arms: "Small arms",
  vehicles: "Vehicles",
  research: "Research",
};

/** Stock of a resource, mirroring `ResourceMeta` in the `core` crate's projection. */
export type ResourceStock = {
  quantity: number;
  /** Gained next turn: income, and what buildings make. */
  income: number;
  /** Consumed next turn: depletion, buildings' maintenance, and divisions' upkeep. */
  depletion: number;
  /** The most there is room for, `null` without a limit. */
  limit: number | null;
};

/** How much the quantity changes each turn. */
export const netIncome = ({ income, depletion }: ResourceStock): number => income - depletion;

const quantityFormat = new Intl.NumberFormat("en");
const changeFormat = new Intl.NumberFormat("en", { signDisplay: "exceptZero" });

/** A quantity, its thousands grouped. */
export const formatQuantity = (quantity: number): string => quantityFormat.format(quantity);

/** A change, signed, with a minus sign rather than a hyphen: as wide as the plus sign, so figures line up. */
export const formatChange = (change: number): string => changeFormat.format(change).replace("-", "−");
