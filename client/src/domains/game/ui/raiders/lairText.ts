import { RESOURCE_NAMES, formatQuantity } from "../../resources";
import type { FoundView, LairView } from "../../state/raiders";

/** What the card of a raiders' lair says, in words. */

const LEVELS = ["", "I", "II", "III"];
/** "II", or the figure past the third. */
export const levelText = (level: number): string => LEVELS[level] ?? String(level);

const listed = (finds: readonly FoundView[], count: (found: FoundView) => number): string | null =>
  finds
    .filter((found) => count(found) > 0)
    .map((found) => `${formatQuantity(count(found))} ${RESOURCE_NAMES[found.resource].toLowerCase()}`)
    .join(", ") || null;

/** "400 credits, 200 metals": what is there whatever its raiders brought back. `null` for nothing. */
export const rewardText = (finds: readonly FoundView[]): string | null =>
  listed(finds, ({ amount, stolen }) => amount - stolen);

/** "164 credits": what its raiders stole, which goes to whoever clears it. */
export const stolenText = (finds: readonly FoundView[]): string | null => listed(finds, ({ stolen }) => stolen);

/** "50 metals": what there is no room for. */
export const lostText = (finds: readonly FoundView[]): string | null => listed(finds, ({ lost }) => lost);

/**
 * "2 bands, 1 gun trucks", "Nobody" for a lair left alone. The word their names start with like the lair's goes without
 * saying: a bandit camp is guarded by bandits.
 */
export const guardsText = (lair: string, { guards }: Pick<NonNullable<LairView["seen"]>, "guards">): string => {
  const [side] = lair.split(" ");
  return (
    guards
      .map(({ name, count }) => {
        const short = name.startsWith(`${side} `) ? name.slice(side.length + 1) : name.toLowerCase();
        return `${count} ${short}${count === 1 || short.endsWith("s") ? "" : "s"}`;
      })
      .join(", ") || "Nobody"
  );
};

/** "Ends the truce, 12 turns early": what clearing a lair of raiders who were paid comes to. */
export const truceText = (turns: number): string => `Ends the truce, ${turns} ${turns === 1 ? "turn" : "turns"} early`;

/** "Rises to III in 18 turns", `null` for a lair that stays at its level. */
export const riseText = ({ level, seen }: Pick<LairView, "level" | "seen">): string | null => {
  const turns = seen?.risesIn ?? null;
  return turns === null ? null : `Rises to ${levelText(level + 1)} ${turns <= 1 ? "next turn" : `in ${turns} turns`}`;
};
