import { BuildingState } from "../../session/protocol";
import type { SlotFigures, TileBuilding } from "../../state/tileDetails";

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
export const cutOffText = ({ outpost, beside }: Pick<TileBuilding, "outpost" | "beside">, works: boolean): string => {
  const waits = works ? " Its works wait." : "";
  if (outpost) {
    return `Out of supply: it does nothing and costs nothing until supply reaches it again.${waits}`;
  }
  const stopped = beside === null ? "outpost that opened this land" : `${beside.toLowerCase()} it goes with`;
  return `The ${stopped} stopped: it does nothing and costs nothing until that one works.${waits}`;
};

/** What becomes of what a building stores while it does nothing: it is only lost with the building. */
const KEPT = " What it holds is kept, and nothing more comes in.";

/**
 * What a building standing is up to, the worst first: its state is what last turn left, and `short` what
 * core forecasts of the next one's electricity.
 */
export const buildingStatus = (
  { state, outpost, beside, cutOff }: Pick<TileBuilding, "state" | "outpost" | "beside" | "cutOff">,
  { short = false, stores }: Pick<SlotFigures, "short" | "stores">,
): BuildingStatus => {
  const kept = stores ? KEPT : "";
  const is = (bit: number) => (state & bit) !== 0;
  const off = is(BuildingState.SwitchedOff);
  const upgrading = is(BuildingState.Upgrading);
  if (off) {
    return {
      badge: { text: "Off", tone: "neutral" },
      note: { text: `Switched off: it does nothing and costs nothing.${kept}`, alarming: false },
      off,
      upgrading,
      idle: true,
      drawing: false,
    };
  }
  if (cutOff) {
    return {
      badge: { text: "Cut off", tone: "warning" },
      note: { text: cutOffText({ outpost, beside }, upgrading) + kept, alarming: true },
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
      note: { text: `Its upkeep could not be paid: it does nothing until it is.${kept}`, alarming: true },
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
