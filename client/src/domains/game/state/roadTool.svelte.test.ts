import { flushSync } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";

import { RoadGround, type RoadRoute } from "../session/protocol";
import { type RoadTool, createRoadTool } from "./roadTool.svelte";

/** A row of tiles: a settlement, open ground, a mountain in the middle of it, and an outpost at the end. */
const [TOWN, NEAR, FAR, PEAK, POST] = [0, 1, 2, 3, 4];
const GROUND = Uint8Array.of(
  RoadGround.Start,
  RoadGround.Open,
  RoadGround.Open,
  RoadGround.Mountains,
  RoadGround.Start,
);

const roadThrough = (stops: readonly number[]): RoadRoute => ({
  kind: "plan",
  path: [...stops],
  tiles: stops.length - 1,
  cost: { credits: 20 * (stops.length - 1) },
  turns: stops.length - 1,
  walkBefore: 2 * (stops.length - 1),
  walkAfter: stops.length - 1,
});

/** Let every answer already given be heard. */
const settle = async () => {
  await new Promise((resolve) => setTimeout(resolve));
  flushSync();
};

describe("the road tool", () => {
  let tool: RoadTool;
  let ground: () => Promise<Uint8Array>;
  /** What was asked of the simulation, each with what answers it. */
  let asked: { stops: readonly number[]; answer: (route: RoadRoute | null) => void }[];
  /** Whether the simulation answers by itself, at once. */
  let prompt: boolean;

  const path = () => tool.plan?.path ?? null;

  beforeEach(async () => {
    ground = () => Promise.resolve(GROUND);
    asked = [];
    prompt = true;
    tool = createRoadTool({
      ground: () => ground(),
      route: (stops) =>
        prompt ? Promise.resolve(roadThrough(stops)) : new Promise((answer) => asked.push({ stops, answer })),
    });
    tool.open();
    await settle();
  });

  it("starts from a settlement, an outpost or a road, and nowhere else", () => {
    tool.pick(NEAR, false);
    expect(tool.start).toBeNull();
    tool.pick(PEAK, false);
    expect(tool.start).toBeNull();
    tool.pick(TOWN, false);
    expect([tool.start, tool.end]).toStrictEqual([TOWN, null]);
  });

  it("follows the pointer until its end is picked", async () => {
    tool.pick(TOWN, false);
    tool.hover(NEAR);
    await settle();
    expect([path(), tool.settled, tool.ready]).toStrictEqual([[TOWN, NEAR], false, true]);
    tool.hover(null);
    expect(path()).toBeNull();

    tool.hover(FAR);
    tool.pick(FAR, false);
    tool.hover(NEAR);
    await settle();
    expect([path(), tool.settled]).toStrictEqual([[TOWN, FAR], true]);
  });

  it("ends elsewhere with another click", async () => {
    tool.pick(TOWN, false);
    tool.pick(FAR, false);
    tool.pick(POST, false);
    await settle();
    expect(path()).toStrictEqual([TOWN, POST]);
  });

  it("passes by the tiles picked with Shift, in order, until it has an end", async () => {
    tool.pick(TOWN, false);
    tool.pick(FAR, true);
    tool.pick(FAR, true);
    tool.pick(NEAR, true);
    await settle();
    expect(path()).toStrictEqual([TOWN, FAR, NEAR]);
    expect(tool.settled, "it goes on from there").toBe(false);
    tool.pick(POST, false);
    await settle();
    expect(path()).toStrictEqual([TOWN, FAR, NEAR, POST]);
    tool.pick(PEAK, true);
    tool.pick(FAR, true);
    await settle();
    expect(path(), "a new end, the tiles to pass by kept").toStrictEqual([TOWN, FAR, NEAR, FAR]);
  });

  it("says where no road can go, and draws none there", async () => {
    tool.pick(TOWN, false);
    tool.pick(PEAK, false);
    await settle();
    expect(tool.barred).toStrictEqual({ tile: PEAK, ground: RoadGround.Mountains });
    expect([tool.end, path()]).toStrictEqual([null, null]);
    tool.hover(NEAR);
    expect(tool.barred).toBeNull();
  });

  it("tells why there is no road through the tiles picked", async () => {
    prompt = false;
    tool.pick(TOWN, false);
    tool.pick(POST, false);
    asked[0].answer({ kind: "refused", reason: "there is no way for a road there", tile: null });
    await settle();
    expect([path(), tool.refusal, tool.ready]).toStrictEqual([null, "there is no way for a road there", false]);
  });

  it("asks for one way at a time, and ends with the last one wanted", async () => {
    prompt = false;
    tool.pick(TOWN, false);
    tool.hover(NEAR);
    tool.hover(FAR);
    tool.hover(POST);
    expect(asked.map(({ stops }) => stops)).toStrictEqual([[TOWN, NEAR]]);
    asked[0].answer(roadThrough(asked[0].stops));
    await settle();
    expect([path(), tool.ready], "shown meanwhile, not to be ordered").toStrictEqual([[TOWN, NEAR], false]);
    expect(asked.map(({ stops }) => stops)).toStrictEqual([
      [TOWN, NEAR],
      [TOWN, POST],
    ]);
    asked[1].answer(roadThrough(asked[1].stops));
    await settle();
    expect([path(), tool.ready]).toStrictEqual([[TOWN, POST], true]);
  });

  it("forgets an answer that comes once the road is dropped, or started elsewhere", async () => {
    prompt = false;
    tool.pick(TOWN, false);
    tool.pick(FAR, false);
    tool.drop();
    tool.pick(POST, false);
    asked[0].answer(roadThrough(asked[0].stops));
    await settle();
    expect([tool.start, path()]).toStrictEqual([POST, null]);
  });

  it("asks again once the world has changed", async () => {
    tool.pick(TOWN, false);
    tool.pick(FAR, false);
    await settle();
    prompt = false;
    tool.refresh();
    expect([path(), tool.ready], "still shown").toStrictEqual([[TOWN, FAR], false]);
    await settle();
    asked[0].answer({ kind: "refused", reason: "there is a road there already", tile: null });
    await settle();
    expect([path(), tool.refusal]).toStrictEqual([null, "there is a road there already"]);
  });

  it("keeps the ground of the latest world", async () => {
    let late: (ground: Uint8Array) => void = () => {};
    ground = () => new Promise((resolve) => (late = resolve));
    tool.refresh();
    const older = late;
    tool.refresh();
    late(GROUND);
    await settle();
    older(new Uint8Array(GROUND.length));
    await settle();
    expect(tool.ground).toBe(GROUND);
  });

  it("goes back a step at a time: the road, then the tool", async () => {
    tool.pick(TOWN, false);
    tool.pick(FAR, false);
    await settle();
    tool.back();
    expect([tool.on, tool.start, path()]).toStrictEqual([true, null, null]);
    tool.back();
    expect([tool.on, tool.ground]).toStrictEqual([false, null]);
    tool.pick(TOWN, false);
    expect(tool.start, "put away").toBeNull();
  });
});
