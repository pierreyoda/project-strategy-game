import { BuildingState } from "../../session/protocol";
import type { TileBuilding } from "../../state/tileDetails";

/** How a building stands, in the words the panels share. */
export type BuildingStatus = {
  badge: { text: string; tone: "neutral" | "accent" | "warning" | "danger" } | null;
  /** Why it makes nothing, or is about to. */
  note: { text: string; alarming: boolean } | null;
  /** Whether its owner switched it off. */
  off: boolean;
  upgrading: boolean;
  /** Whether it makes nothing next turn, as things stand, and takes none of its upkeep either. */
  idle: boolean;
  /** Whether it still asks for its electricity: not when it is off, nor when its upkeep cannot be paid. */
  drawing: boolean;
};

/** Why a building is cut off, and until when: its works, if any, wait too. */
export const cutOffText = (outpost: boolean, works: boolean): string => {
  const waits = works ? " Its works wait." : "";
  return outpost
    ? `Out of supply: it does nothing and costs nothing until supply reaches it again.${waits}`
    : `The outpost that opened this land stopped: it does nothing and costs nothing until that one works.${waits}`;
};

/**
 * What a building standing is up to, the worst first: its state is what last turn left, and `short` what
 * core forecasts of the next one's electricity.
 */
export const buildingStatus = (
  { state, outpost, cutOff }: Pick<TileBuilding, "state" | "outpost" | "cutOff">,
  short: boolean,
): BuildingStatus => {
  const is = (bit: number) => (state & bit) !== 0;
  const off = is(BuildingState.SwitchedOff);
  const upgrading = is(BuildingState.Upgrading);
  if (off) {
    return {
      badge: { text: "Off", tone: "neutral" },
      note: { text: "Switched off: it does nothing and costs nothing.", alarming: false },
      off,
      upgrading,
      idle: true,
      drawing: false,
    };
  }
  if (cutOff) {
    return {
      badge: { text: "Cut off", tone: "warning" },
      note: { text: cutOffText(outpost, upgrading), alarming: true },
      off,
      upgrading,
      idle: true,
      drawing: false,
    };
  }
  if (short || is(BuildingState.Unpowered)) {
    const text = short
      ? "There is not enough electricity for it: the turn ends once enough is switched off."
      : "It went without electricity last turn.";
    return {
      badge: { text: "No power", tone: "danger" },
      note: { text, alarming: true },
      off,
      upgrading,
      idle: short,
      drawing: true,
    };
  }
  if (is(BuildingState.Halted)) {
    return {
      badge: { text: "Halted", tone: "danger" },
      note: { text: "Its upkeep could not be paid: it does nothing until it is.", alarming: true },
      off,
      upgrading,
      idle: true,
      drawing: false,
    };
  }
  return {
    badge: upgrading ? { text: "Upgrading", tone: "accent" } : null,
    note: null,
    off,
    upgrading,
    idle: false,
    drawing: true,
  };
};
