import { describe, expect, it } from "vitest";

import type { ResearchMeta } from "../session/protocol";
import {
  type ResearchView,
  isIdle,
  isLearned,
  isResearchKey,
  leftOf,
  lockOn,
  projectOf,
  researchOf,
  researchedLater,
  researchedNow,
  researchedWithout,
  routeTo,
  statusOf,
  turnsTo,
} from "./research";
import { NO_OUTPOSTS, TECHNOLOGIES, researchOfNone, worldOf } from "./testWorld";

const viewOf = (overrides: Partial<ResearchMeta> = {}): ResearchView => ({
  technologies: TECHNOLOGIES,
  own: researchOfNone(overrides),
});
const idsOf = (technologies: { id: string }[]) => technologies.map(({ id }) => id);

describe("isResearchKey", () => {
  const press = (key: string, held = {}) =>
    isResearchKey({ key, ctrlKey: false, metaKey: false, altKey: false, ...held });

  it("is T, whatever the case, and no shortcut of the system's", () => {
    expect([press("t"), press("T"), press("r")]).toStrictEqual([true, true, false]);
    expect(press("t", { metaKey: true })).toBe(false);
  });
});

describe("research", () => {
  it("is there for a scenario that has some", () => {
    expect(researchOf(null)).toBeNull();
    expect(researchOf(worldOf(1, {}, [{}]).meta)).toBeNull();
    const research = researchOfNone();
    expect(researchOf(worldOf(1, { research }, [{}]).meta)).toStrictEqual({
      technologies: TECHNOLOGIES,
      own: research,
    });
  });

  it("knows where each technology stands", () => {
    const view = viewOf({ known: ["drilling"], queue: ["census", "drafts"] });
    expect(TECHNOLOGIES.map((technology) => statusOf(view, technology))).toStrictEqual([
      "known",
      "current",
      "queued",
      "closed",
    ]);
    expect(statusOf(viewOf(), TECHNOLOGIES[1])).toBe("open");
  });

  it("leads to a technology through all it needs, each after its own", () => {
    expect(idsOf(routeTo(viewOf(), "beacons"))).toStrictEqual(["drilling", "census", "drafts", "beacons"]);
    expect(idsOf(routeTo(viewOf({ known: ["drilling", "census"] }), "beacons"))).toStrictEqual(["drafts", "beacons"]);
    expect(routeTo(viewOf({ known: ["drilling"] }), "drilling")).toStrictEqual([]);
  });

  it("puts what is picked first with all it needs, or last, and never twice", () => {
    const queued = viewOf({ known: ["drilling"], queue: ["census"], progress: { census: 4 } });
    expect(researchedNow(queued, "beacons")).toStrictEqual(["census", "drafts", "beacons"]);
    expect(researchedLater(queued, "beacons")).toStrictEqual(["census", "drafts", "beacons"]);
    const other = viewOf({ queue: ["drilling"] });
    expect(researchedNow(other, "census")).toStrictEqual(["census", "drilling"]);
    expect(researchedLater(other, "census")).toStrictEqual(["drilling", "census"]);
    // one that was last comes first
    expect(researchedNow(viewOf({ queue: ["drilling", "census"] }), "census")).toStrictEqual(["census", "drilling"]);
  });

  it("takes out what waits for what is taken out", () => {
    const view = viewOf({ queue: ["drilling", "census", "drafts", "beacons"] });
    expect(researchedWithout(view, "census")).toStrictEqual(["drilling"]);
    expect(researchedWithout(view, "drafts")).toStrictEqual(["drilling", "census"]);
    expect(researchedWithout(view, "beacons")).toStrictEqual(["drilling", "census", "drafts"]);
  });

  it("counts the turns to one from what is left of all that comes before it", () => {
    const view = viewOf({ queue: ["census", "drilling"], progress: { census: 7.5 } });
    expect(leftOf(view, TECHNOLOGIES[1])).toBe(2.5);
    expect(turnsTo(view, "census")).toBe(1);
    // 12.5 points at 2.5 a turn
    expect(turnsTo(view, "drilling")).toBe(5);
    // out of the queue, as if researched at once: 2.5, 10 and 30
    expect(turnsTo(view, "drafts")).toBe(17);
    expect(turnsTo(viewOf({ points: 0 }), "census")).toBeNull();
    // hundredths that do not add up exactly in binary make no turn more
    expect(turnsTo(viewOf({ points: 0.7, progress: { census: 7.9 } }), "census")).toBe(3);
  });

  it("tells what is under way", () => {
    expect(projectOf(viewOf({ queue: ["drilling", "census"], progress: { drilling: 5 } }))).toStrictEqual({
      name: "Drilling",
      done: 5,
      cost: 10,
      turns: 2,
    });
    expect(projectOf(viewOf())).toBeNull();
    expect(isLearned(viewOf())).toBe(false);
    expect(isLearned(viewOf({ known: idsOf(TECHNOLOGIES) }))).toBe(true);
  });

  it("is idle while nothing is queued and there is something left to learn", () => {
    expect(isIdle(viewOf())).toBe(true);
    expect(isIdle(viewOf({ queue: ["census"] }))).toBe(false);
    const all = idsOf(TECHNOLOGIES);
    expect(isIdle(viewOf({ known: all.slice(0, -1) }))).toBe(true);
    expect(isIdle(viewOf({ known: all }))).toBe(false);
  });

  it("tells what keeps a level or a division from being ordered", () => {
    const { meta } = worldOf(1, { research: researchOfNone({ queue: ["drilling"] }), outposts: NO_OUTPOSTS }, [{}]);
    const mine = (level: number) => lockOn(meta, { type: "building", template: "mine", level });
    expect(mine(1)).toBeNull();
    expect(mine(2)).toStrictEqual({ technology: "drilling", name: "Drilling", status: "current", turns: 4 });
    expect(lockOn(meta, { type: "unit", template: "infantry" })).toStrictEqual({
      technology: "drafts",
      name: "Drafts",
      status: "closed",
      turns: 20,
    });
    // it would come last: after the census and its own needs
    const behind = worldOf(1, { research: researchOfNone({ queue: ["census"] }) }, [{}]).meta;
    expect(lockOn(behind, { type: "building", template: "mine", level: 2 })).toMatchObject({
      status: "open",
      turns: 8,
    });
    const waiting = worldOf(1, { research: researchOfNone({ queue: ["census", "drilling"] }) }, [{}]).meta;
    expect(lockOn(waiting, { type: "building", template: "mine", level: 2 })).toMatchObject({
      status: "queued",
      turns: 8,
    });
    const known = worldOf(1, { research: researchOfNone({ known: ["drilling"] }) }, [{}]).meta;
    expect(lockOn(known, { type: "building", template: "mine", level: 2 })).toBeNull();
    expect(lockOn(worldOf(1, {}, [{}]).meta, { type: "building", template: "mine", level: 2 })).toBeNull();
  });
});
