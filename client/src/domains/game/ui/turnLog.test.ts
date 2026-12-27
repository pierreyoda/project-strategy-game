import { describe, expect, it } from "vitest";

import type { GameEvent } from "../session/protocol";
import { logLineOf } from "./turnLog";

const VIEWER = 0;
const RIVAL = 1;

const lineOf = (event: GameEvent) => logLineOf({ kind: "event", event }, VIEWER);

describe("the turn log", () => {
  it("tells what the simulation says of the viewer's orders and of the world, and never of a rival's", () => {
    const message = "Bought 70 metals for 385 credits.";
    expect(lineOf({ type: "log", nation: VIEWER, message })).toBe(message);
    expect(lineOf({ type: "log", nation: null, message })).toBe(message);
    expect(lineOf({ type: "log", nation: RIVAL, message })).toBeNull();
  });

  it("keeps how a rival's buildings fare to itself", () => {
    const completed = { type: "buildingCompleted", building: 3, level: 1 } as const;
    expect(lineOf({ ...completed, nation: VIEWER })).toBe("A building was completed.");
    expect(lineOf({ ...completed, nation: RIVAL })).toBeNull();
  });

  it("says why an order was refused", () => {
    const rejection = { kind: "tradeRefused", message: "no trade: there is room for 10 more oil" } as const;
    expect(logLineOf({ kind: "rejected", rejection }, VIEWER)).toBe(rejection.message);
  });
});
