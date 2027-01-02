import { RESOURCES, RESOURCE_NAMES, formatChange } from "../../resources";
import type { EffectFigure, EffectMeta, TraitKind, WorksOf } from "../../session/protocol";

/** What effects do, in words: written from the figures themselves, so that whatever a scenario defines reads. */

/** What a kind of trait is called. */
export const TRAIT_KIND_NAMES: Record<TraitKind, string> = {
  physical: "Physical",
  personality: "Personality",
  lifestyle: "Lifestyle",
  ability: "Ability",
  custom: "Particular",
};

/** What effects of the same size do: "+20%" of "metals from its buildings". */
export type EffectLine = {
  /** What they move, and of what: the same figure of each. */
  figure: EffectFigure;
  of: readonly EffectMeta["of"][];
  change: string;
  what: string;
  /** Whether the settlement is better off for it. */
  good: boolean;
};

const listed = new Intl.ListFormat("en", { type: "conjunction" });

const WORKS: Record<WorksOf, string> = { buildings: "buildings", districts: "districts", levels: "its next level" };

type Of = EffectMeta["of"];

/** "metals", "food and water", "everything but electricity and research". */
const resourcesText = (of: readonly Of[]): string => {
  const named = RESOURCES.filter((resource) => of.includes(resource));
  const others = RESOURCES.filter((resource) => !of.includes(resource));
  const name = (resource: (typeof RESOURCES)[number]) => RESOURCE_NAMES[resource].toLowerCase();
  if (others.length === 0) {
    return "everything";
  }
  // what is left out is the shorter to say
  return others.length < 3 ? `everything but ${listed.format(others.map(name))}` : listed.format(named.map(name));
};

/** "buildings and its next level", "all works". */
const worksText = (of: readonly Of[]): string => {
  const named = (Object.keys(WORKS) as WorksOf[]).filter((works) => of.includes(works));
  return named.length === Object.keys(WORKS).length ? "all works" : listed.format(named.map((works) => WORKS[works]));
};

/** By a share of the whole, or by so many units. */
type By = "percent" | "units";

type Wording = {
  /** What it changes, given which ones. */
  what: (of: readonly Of[], by: By) => string;
  /** Whether more of it is better. */
  more: "good" | "bad";
  /** What a unit of it is called, where the figure alone would not say. */
  unit?: [one: string, several: string];
};

const WORDINGS: Record<EffectFigure, Wording> = {
  production: {
    // units are had from each building, a share from all of them alike
    what: (of, by) => `${resourcesText(of)} from ${by === "units" ? "each building that makes some" : "its buildings"}`,
    more: "good",
  },
  maintenance: {
    what: (of, by) =>
      `${resourcesText(of)} to run ${by === "units" ? "each building that takes some" : "its buildings"}`,
    more: "bad",
  },
  cost: { what: (of) => `cost of ${worksText(of)}`, more: "bad" },
  turns: {
    what: (of, by) => `${by === "percent" ? "turns " : ""}for ${worksText(of)}`,
    more: "bad",
    unit: ["turn", "turns"],
  },
  taxes: { what: () => "taxes", more: "good" },
  meals: { what: (of) => `${resourcesText(of)} for its people`, more: "bad" },
  // a share of its people itself, so that a unit is no percent: +1% would read as a share of that share
  growth: {
    what: (_, by) => `${by === "units" ? "of " : ""}growth each turn`,
    more: "good",
    unit: ["point", "points"],
  },
  leaving: { what: () => "people leaving in hard times", more: "bad" },
  housing: { what: () => "housing", more: "good" },
  electricity: { what: () => "electricity for the settlement itself", more: "bad" },
  supply: { what: () => "reach of its supply", more: "good" },
  sight: { what: (_, by) => (by === "units" ? "of sight" : "sight"), more: "good", unit: ["tile", "tiles"] },
};

/** What effects do, a line for each size of each figure: those that do the same to several share one. */
export const effectLines = (effects: readonly EffectMeta[]): EffectLine[] => {
  const alike = new Map<string, { figure: EffectFigure; by: By; amount: number; of: Of[] }>();
  for (const effect of effects) {
    for (const by of ["percent", "units"] as const) {
      const amount = effect[by];
      const key = `${effect.figure} ${by} ${amount}`;
      const known = alike.get(key);
      if (known) {
        known.of.push(effect.of);
      } else if (amount !== 0) {
        alike.set(key, { figure: effect.figure, by, amount, of: [effect.of] });
      }
    }
  }
  return [...alike.values()].map(({ figure, by, amount, of }) => {
    const { what, more, unit } = WORDINGS[figure];
    const units = unit ? ` ${unit[Math.abs(amount) === 1 ? 0 : 1]}` : "";
    return {
      figure,
      of,
      change: `${formatChange(amount)}${by === "percent" ? "%" : units}`,
      what: what(of, by),
      good: amount > 0 === (more === "good"),
    };
  });
};
