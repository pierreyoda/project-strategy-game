import type { UnitPay } from "../state/divisions";
import type { UnitSupply } from "../state/outposts";

/** How a unit's supply reads: its state, whether it is one to worry about, and what it or its pay costs the unit. */
export type UnitSupplyText = { label: string; alarming: boolean; cost: { text: string; alarming: boolean } | null };

/** Like `logistics::TURNS_BEFORE_SLOWED` in the `core` crate: the turns out of supply before a unit is slowed. */
const TURNS_BEFORE_SLOWED = 2;

const turnsOut = (turns: number): string => `Out for ${turns} ${turns === 1 ? "turn" : "turns"}`;

/** What going without for `turns` already costs, one more being about to end. */
const costOf = (turns: number): string =>
  turns >= TURNS_BEFORE_SLOWED
    ? "it recovers no suppressed company, and moves half as far."
    : "it recovers no suppressed company. One more turn, and it moves half as far.";

const sentence = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1);

export const unitSupplyText = (
  { turns, supplied }: UnitSupply,
  { unpaid, short }: Pick<UnitPay, "unpaid" | "short">,
): UnitSupplyText => {
  if (!supplied) {
    return turns === 0
      ? {
          label: "Beyond supply",
          alarming: true,
          cost: { text: "If it ends the turn here, it recovers no suppressed company.", alarming: true },
        }
      : { label: turnsOut(turns), alarming: true, cost: { text: sentence(costOf(turns)), alarming: true } };
  }
  if (short) {
    const text =
      turns === 0
        ? "Nothing is left to pay it with. If the turn ends so, it recovers no suppressed company, as if out of supply."
        : `Unpaid, it gets by as if out of supply: ${costOf(turns)}`;
    return { label: "In supply", alarming: false, cost: { text, alarming: true } };
  }
  if (turns === 0) {
    return { label: "In supply", alarming: false, cost: null };
  }
  // it moved back in, or is paid again: what it goes without lasts until the turn ends
  const slowed = turns >= TURNS_BEFORE_SLOWED;
  return {
    label: unpaid ? "In supply" : "Back in supply",
    alarming: false,
    cost: {
      text: `Once the turn ends, it recovers suppressed companies again${slowed ? " and moves as far as it can" : ""}.`,
      alarming: false,
    },
  };
};
