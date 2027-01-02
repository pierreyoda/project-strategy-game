import type { TierBonuses } from "../session/protocol";
import type { Dilution, ExperienceView } from "../state/experience";

const plural = (count: number, one: string, many = `${one}s`): string => `${count} ${count === 1 ? one : many}`;

/** What a tier gives, one thing after the other: nothing for the one units start in. */
export const bonusTexts = (bonuses: TierBonuses): string[] => {
  // the scenario has a figure for each, and they are rarely apart
  const longer = Math.max(bonuses.noAttack, bonuses.suppressed, bonuses.losing);
  return [
    bonuses.attack > 0 && `attack odds +${bonuses.attack}`,
    bonuses.defence > 0 && `defence odds +${bonuses.defence}`,
    bonuses.recovery > 0 &&
      `${bonuses.recovery} more suppressed ${bonuses.recovery === 1 ? "company" : "companies"} recovered a turn`,
    bonuses.movement > 0 && `movement +${bonuses.movement}`,
    bonuses.sight > 0 && `sight +${bonuses.sight}`,
    bonuses.digsInAtOnce && "digs in as soon as it stops",
    bonuses.overruns > 0 && `${bonuses.overruns}% likelier to attack again`,
    longer > 0 && `holds out ${plural(longer, "turn")} longer without supply`,
  ].filter((text) => text !== false);
};

/** "38 XP to Veteran". */
export const aheadText = ({ next, learned, asked }: ExperienceView): string =>
  next ? `${asked - learned} XP to ${next.name}` : "Maximum rank";

/** What recruits cost a unit: "6 experience lost", and the tier it is back to. */
export const dilutionText = ({ points, tier }: Dilution): string =>
  `${points} experience lost${tier ? `, back to ${tier.name.toLowerCase()}` : ""}`;
