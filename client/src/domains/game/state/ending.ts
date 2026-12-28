import { nationName } from "../nations";
import type { ProjectionMeta } from "../session/protocol";
import { nationPeopleOf } from "./people";

/** How the game ended for the viewer. */
export type Ending =
  | { won: true; turn: number; fallen: readonly string[]; settlements: number; people: number }
  /** `seat` was its last settlement. `winner` is `null` while others still play on. */
  | { won: false; turn: number; seat: string; winner: string | null };

/** `null` while the viewer is still in the game, and others with it. */
export const endingOf = (meta: ProjectionMeta | null): Ending | null => {
  if (!meta) {
    return null;
  }
  const { nations, viewer, outcome } = meta;
  const fallen = nations.find(({ id }) => id === viewer)?.fallen;
  if (fallen) {
    const { turn, seat } = fallen;
    return { won: false, turn, seat, winner: outcome && nationName(nations, outcome.winner) };
  }
  if (outcome?.winner !== viewer) {
    return null;
  }
  const people = nationPeopleOf(meta);
  return {
    won: true,
    turn: outcome.turn,
    fallen: nations.filter((nation) => nation.fallen).map(({ name }) => name),
    settlements: people.settlements.length,
    people: people.count,
  };
};
