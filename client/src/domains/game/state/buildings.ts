import { BuildingState } from "../session/protocol";

/** What a building that stands does nothing in: switched off, its upkeep unpaid, or no electricity for it. */
const DISABLED_STATES = BuildingState.Halted | BuildingState.SwitchedOff | BuildingState.Unpowered;

/**
 * Whether a building stands without working, which greys it wherever it is drawn. One still going up is not:
 * there is nothing yet to work. One being upgraded works at the level it has. A rival's is only ever known to be
 * going up: that it stopped is not the viewer's to see, so it is drawn as if at work.
 */
export const isDisabled = ({ state, cutOff }: { state: number; cutOff: boolean }): boolean =>
  (state & BuildingState.UnderConstruction) === 0 && ((state & DISABLED_STATES) !== 0 || cutOff);
