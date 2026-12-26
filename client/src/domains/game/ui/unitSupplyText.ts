import type { UnitSupply } from "../state/outposts";

/** How a unit's supply reads: its state, whether it is one to worry about, and what it costs the unit. */
export type UnitSupplyText = { label: string; alarming: boolean; cost: string | null };

/** Like `logistics::TURNS_BEFORE_SLOWED` in the `core` crate: the turns out of supply before a unit is slowed. */
const TURNS_BEFORE_SLOWED = 2;

const turnsOut = (turns: number): string => `Out for ${turns} ${turns === 1 ? "turn" : "turns"}`;

export const unitSupplyText = ({ turns, supplied }: UnitSupply): UnitSupplyText => {
  const slowed = turns >= TURNS_BEFORE_SLOWED;
  if (supplied) {
    // it moved back in: what it goes without lasts until the turn ends
    return {
      label: turns === 0 ? "In supply" : "Back in supply",
      alarming: false,
      cost:
        turns === 0
          ? null
          : `Once the turn ends, it recovers suppressed companies again${slowed ? " and moves as far as it can" : ""}.`,
    };
  }
  if (turns === 0) {
    return {
      label: "Beyond supply",
      alarming: true,
      cost: "If it ends the turn here, it recovers no suppressed company.",
    };
  }
  return {
    label: turnsOut(turns),
    alarming: true,
    cost: slowed
      ? "It recovers no suppressed company, and moves half as far."
      : "It recovers no suppressed company. One more turn, and it moves half as far.",
  };
};
