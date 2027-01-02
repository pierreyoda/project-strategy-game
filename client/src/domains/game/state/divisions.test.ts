import { describe, expect, it } from "vitest";

import { SettlementStage } from "../../map/entities";
import type { SettlementHoldings } from "../session/protocol";
import { divisionsOf, payrollOf, unitPayOf } from "./divisions";
import { COLONY, FOOTHOLD, VIEWER, holdingsOf, researchOfNone, worldOf } from "./testWorld";

const HOME = 0;

/** The divisions of the viewer's settlement holding `holdings`, on turn 5. */
const divisions = (holdings: Partial<SettlementHoldings>, unitTemplates?: []) => {
  const settlements = [{ id: HOME, name: "Landfall", holdings: holdingsOf(holdings) }];
  // nothing in stock, and nothing coming in
  const { meta } = worldOf(1, { settlements, resources: [] }, [{ owner: VIEWER, settlement: true }]);
  return divisionsOf(unitTemplates ? { ...meta, unitTemplates } : meta, HOME);
};

describe("the divisions of a settlement", () => {
  it("are those that can be raised, and how many people each lacks", () => {
    const able = divisions({ level: COLONY, nextLevel: null, recruits: 1200 });
    expect(able).toMatchObject({ raising: null, recruits: { count: 1200, kept: 1000 }, from: null });
    // the guards a nation starts with are never raised
    expect(able?.choices).toStrictEqual([
      {
        template: "infantry",
        type: "infantry_division",
        movement: 2,
        sight: 2,
        companies: 4,
        climbs: false,
        upkeep: { credits: 1 },
        cost: { credits: 150, small_arms: 40 },
        people: 1000,
        turns: 5,
        missing: 0,
        lacking: [
          { resource: "credits", missing: 150, turns: null, noRoom: false },
          { resource: "small_arms", missing: 40, turns: null, noRoom: false },
        ],
      },
    ]);
    expect(divisions({ level: COLONY, recruits: 250 })?.choices[0].missing).toBe(750);
  });

  it("come the quickest first, whatever the order they are defined in", () => {
    const settlements = [{ id: HOME, name: "Landfall", holdings: holdingsOf({ level: COLONY, recruits: 1200 }) }];
    const { meta } = worldOf(1, { settlements }, [{ owner: VIEWER, settlement: true }]);
    const [infantry] = meta.unitTemplates;
    const taking = (id: string, turns: number) => ({
      ...infantry,
      id,
      recruitment: { ...infantry.recruitment!, turns },
    });
    const unitTemplates = [taking("tanks", 7), infantry, taking("motorized", 6)];
    const templates = divisionsOf({ ...meta, unitTemplates }, HOME)?.choices.map(({ template }) => template);
    expect(templates).toStrictEqual(["infantry", "motorized", "tanks"]);
  });

  it("say what the nation has to learn for one", () => {
    const settlements = [{ id: HOME, name: "Landfall", holdings: holdingsOf({ level: COLONY, recruits: 1200 }) }];
    const locked = (known: string[]) => {
      const { meta } = worldOf(1, { settlements, research: researchOfNone({ known }) }, [{ settlement: true }]);
      return divisionsOf(meta, HOME)?.choices[0].lock?.name;
    };
    expect(locked([])).toBe("Drafts");
    expect(locked(["census", "drilling", "drafts"])).toBeUndefined();
  });

  it("wait for the level that raises some", () => {
    const foothold = { level: FOOTHOLD, nextLevel: COLONY, recruits: null };
    expect(divisions(foothold)).toMatchObject({ recruits: null, from: SettlementStage.Colony });
    const never = { ...COLONY, recruitsAbove: null };
    expect(divisions({ ...foothold, nextLevel: never })?.from).toBeNull();
    expect(divisions({ ...foothold, nextLevel: null })?.from).toBeNull();
  });

  it("tell of the one under way, and of the turn it is done", () => {
    const raising = { kind: 0, turnsLeft: 2, turnsTotal: 5 };
    expect(divisions({ level: COLONY, recruits: 0, raising })?.raising).toStrictEqual({
      type: "infantry_division",
      turnsLeft: 2,
      turnsTotal: 5,
      endsTurn: 6,
    });
  });

  it("are nothing for a rival's settlement, and where nobody raises any", () => {
    const { meta } = worldOf(1, { settlements: [{ id: HOME, name: "Meridian", holdings: null }] }, [{}]);
    expect(divisionsOf(meta, HOME)).toBeNull();
    expect(divisionsOf(meta, 9)).toBeNull();
    expect(divisions({}, [])).toBeNull();
  });
});

describe("what divisions cost", () => {
  it("is each one's upkeep, whether it gets it, and what disbanding it gives back", () => {
    const payroll = { paid: { credits: 1 }, unpaid: [1], short: [1, 2] };
    const unit = { owner: VIEWER, unit: true };
    // room for 12 of the 20 small arms one leaves behind
    const resources = [{ resource: "small_arms" as const, quantity: 28, income: 0, depletion: 0, limit: 40 }];
    const { meta, units } = worldOf(3, { payroll, resources }, [unit, unit, unit]);
    expect(payrollOf(meta).paid).toStrictEqual({ credits: 1 });
    expect([0, 1, 2].map((id) => unitPayOf(meta, units.get(id)!, { small_arms: 20 }))).toStrictEqual([
      { upkeep: { credits: 1 }, unpaid: false, short: false, returned: { small_arms: 12 } },
      { upkeep: { credits: 1 }, unpaid: true, short: true, returned: { small_arms: 12 } },
      { upkeep: { credits: 1 }, unpaid: false, short: true, returned: { small_arms: 12 } },
    ]);
  });

  it("is nothing before a game", () => {
    expect(payrollOf(null)).toStrictEqual({ paid: {}, unpaid: [], short: [] });
  });
});
