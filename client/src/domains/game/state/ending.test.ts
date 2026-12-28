import { describe, expect, it } from "vitest";

import type { NationMeta, ProjectionMeta } from "../session/protocol";
import { endingOf } from "./ending";
import { RIVAL, VIEWER, holdingsOf, worldOf } from "./testWorld";

const { meta } = worldOf(1, { settlements: [{ id: 0, name: "Landfall", holdings: holdingsOf() }] }, [
  { owner: VIEWER, settlement: true },
]);
const [viewer] = meta.nations;
const LEAGUE: NationMeta = { ...viewer, id: RIVAL, name: "The Tidal League" };
const after = (own: Partial<NationMeta>, theirs: Partial<NationMeta>, outcome: ProjectionMeta["outcome"]) => ({
  ...meta,
  nations: [
    { ...viewer, ...own },
    { ...LEAGUE, ...theirs },
  ],
  outcome,
});

describe("the end of the game", () => {
  it("is not there while both nations stand", () => {
    expect(endingOf(null)).toBeNull();
    expect(endingOf(after({}, {}, null))).toBeNull();
  });

  it("is won once the others have fallen, with what the viewer has left", () => {
    const fallen = { turn: 84, seat: "Northgate", by: VIEWER };
    const won = after({}, { fallen }, { winner: VIEWER, turn: 84 });
    const { people } = holdingsOf();
    expect(endingOf(won)).toStrictEqual({
      won: true,
      turn: 84,
      fallen: ["The Tidal League"],
      settlements: 1,
      people: people.count,
    });
  });

  it("is lost with the last settlement, whether or not others play on", () => {
    const fallen = { turn: 60, seat: "Landfall", by: RIVAL };
    const lost = { won: false, turn: 60, seat: "Landfall" };
    expect(endingOf(after({ fallen }, {}, { winner: RIVAL, turn: 84 }))).toStrictEqual({
      ...lost,
      winner: "The Tidal League",
    });
    expect(endingOf(after({ fallen }, {}, null))).toStrictEqual({ ...lost, winner: null });
  });
});
