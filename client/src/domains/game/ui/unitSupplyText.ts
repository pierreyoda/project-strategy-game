import type { CombatMeta } from "../session/protocol";
import type { UnitPay } from "../state/divisions";
import type { UnitSupply } from "../state/outposts";

/** How a unit's supply reads: its state, whether it is one to worry about, and what it or its pay costs the unit. */
export type UnitSupplyText = { label: string; alarming: boolean; cost: { text: string; alarming: boolean } | null };

/** Like `logistics::TURNS_BEFORE_SLOWED` in the `core` crate: the turns out of supply before a unit is slowed. */
const TURNS_BEFORE_SLOWED = 2;

const turnsOut = (turns: number): string => `Out for ${turns} ${turns === 1 ? "turn" : "turns"}`;

/** What going without costs a unit, and from how many turns on. The rules of combat have figures of their own. */
const stepsOf = (combat: CombatMeta | null): { from: number; text: string }[] => [
  { from: 1, text: "recovers no suppressed company" },
  { from: TURNS_BEFORE_SLOWED, text: "moves half as far" },
  ...(combat
    ? [
        { from: combat.noAttack, text: "cannot attack" },
        { from: combat.suppressed, text: "has every company suppressed" },
        {
          from: combat.losing,
          text: `loses ${combat.loses} ${combat.loses === 1 ? "company" : "companies"} a turn next to an enemy`,
        },
      ]
    : []),
];

/** "a", "a, and b", "a, b, and c". */
const listed = (texts: readonly string[]): string =>
  texts.length < 2 ? texts.join("") : `${texts.slice(0, -1).join(", ")}, and ${texts.at(-1)}`;

/** What going without for `turns` already costs, and what more of it is about to. */
const costOf = (turns: number, combat: CombatMeta | null): string => {
  const steps = stepsOf(combat);
  const now = steps.filter(({ from }) => from <= turns).map(({ text }) => text);
  const next = Math.min(...steps.flatMap(({ from }) => (from > turns ? [from] : [])));
  const then = steps.filter(({ from }) => from === next).map(({ text }) => text);
  const more = next === turns + 1 ? "One more turn" : `${next - turns} more turns`;
  return `it ${listed(now)}.${then.length > 0 ? ` ${more}, and it ${then.join(" and ")}.` : ""}`;
};

const sentence = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);

export const unitSupplyText = (
  { turns, supplied }: UnitSupply,
  { unpaid, short }: Pick<UnitPay, "unpaid" | "short">,
  combat: CombatMeta | null,
): UnitSupplyText => {
  if (!supplied) {
    return turns === 0
      ? {
          label: "Beyond supply",
          alarming: true,
          cost: { text: "If it ends the turn here, it recovers no suppressed company.", alarming: true },
        }
      : { label: turnsOut(turns), alarming: true, cost: { text: sentence(costOf(turns, combat)), alarming: true } };
  }
  if (short) {
    const text =
      turns === 0
        ? "Nothing is left to pay it with. If the turn ends so, it recovers no suppressed company, as if out of supply."
        : `Unpaid, it gets by as if out of supply: ${costOf(turns, combat)}`;
    return { label: "In supply", alarming: false, cost: { text, alarming: true } };
  }
  if (turns === 0) {
    return { label: "In supply", alarming: false, cost: null };
  }
  // it moved back in, or is paid again: what it goes without lasts until the turn ends
  const again = [
    "recovers suppressed companies again",
    ...(turns >= TURNS_BEFORE_SLOWED ? ["moves as far as it can"] : []),
    ...(combat && turns >= combat.noAttack ? ["can attack"] : []),
  ];
  return {
    label: unpaid ? "In supply" : "Back in supply",
    alarming: false,
    cost: {
      text: `Once the turn ends, it ${listed(again)}.`,
      alarming: false,
    },
  };
};
