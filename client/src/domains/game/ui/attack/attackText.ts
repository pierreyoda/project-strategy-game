import type { AttackForecast, CombatFactor, LossChance } from "../../session/protocol";

/** What the interface says of an attack: the simulation has the figures. */

const FACTOR_NAMES: Record<Exclude<CombatFactor, "strength" | "armor">, string> = {
  forest: "Forest",
  hills: "Hills",
  mountains: "Mountains",
  rough_ice: "Rough ice",
  settlement: "Settlement",
  fort: "Fort",
  dug_in: "Dug in",
  pack: "Pack",
  experience: "Experience",
  defender_experience: "Their experience",
};

/** What moves the odds, in a word or two. */
export const factorName = ({ factor, shift }: AttackForecast["factors"][number]): string => {
  switch (factor) {
    case "strength":
      return "Strength";
    case "armor":
      return shift > 0 ? "Tanks" : "Tanks on rough ground";
    default:
      return FACTOR_NAMES[factor];
  }
};

/** The most likely of them: the fewest, between two as likely. */
export const likeliest = (chances: readonly LossChance[]): number =>
  chances.reduce((most, chance) => (chance.percent > most.percent ? chance : most), { companies: 0, percent: 0 })
    .companies;

/** What becomes of the defender, besides what it loses: the chances of each, in percent, those there are none of left out. */
export type Fate = { kind: "destroyed" | "fallsBack" | "cornered" | "holds"; label: string; percent: number };

export const fatesOf = ({ destroyed, fallsBack, cornered }: AttackForecast): Fate[] =>
  (
    [
      { kind: "destroyed", label: "Destroyed", percent: destroyed },
      cornered
        ? { kind: "cornered", label: "All suppressed", percent: fallsBack }
        : { kind: "fallsBack", label: "Falls back", percent: fallsBack },
      { kind: "holds", label: "Holds", percent: 100 - destroyed - fallsBack },
    ] satisfies Fate[]
  ).filter(({ percent }) => percent > 0);

const companies = (count: number): string => `${count} ${count === 1 ? "company" : "companies"}`;

/** What else there is to know of an attack, line by line, for an attacker with so much `movementLeft`. */
export const remarksOf = ({ worn, cornered, overruns }: AttackForecast, movementLeft: number): string[] => [
  ...(worn > 0
    ? [`Earlier attacks this turn cost it ${companies(worn)}: ${worn} more to the odds of driving it off.`]
    : []),
  ...(cornered ? ["It has nowhere to fall back to: all its companies would be suppressed instead."] : []),
  ...(overruns > 0 ? [`${overruns}% chance that the division can attack again, from where it stands.`] : []),
  ...(movementLeft > 0 ? ["It moves no more this turn once it has attacked."] : []),
];

/** What attacking raiders who were paid to leave us alone comes to. */
export const truceText = (raiders: string): string => `Ends the truce with the ${raiders.toLowerCase()}.`;

/** Why an attack cannot be made, as a sentence of its own. */
export const refusalText = (refusal: string): string => `${refusal.charAt(0).toUpperCase()}${refusal.slice(1)}.`;
