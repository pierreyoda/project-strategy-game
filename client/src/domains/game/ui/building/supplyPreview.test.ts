import { describe, expect, it } from "vitest";

import { previewsSupply } from "./supplyPreview";

/** A button previewing `range`, and what it told of it so far. */
const previewing = (range: number) => {
  const told: (number | null)[] = [];
  const button = document.createElement("button");
  const remove = previewsSupply(range, (shown) => told.push(shown))?.(button);
  return { button, told, remove: () => remove?.() };
};
const done = () => Promise.resolve();

describe("showing how far a node would carry supply", () => {
  it("starts when it is pointed at, and stops when it no longer is", async () => {
    const { button, told } = previewing(5);
    button.dispatchEvent(new Event("pointerenter"));
    button.dispatchEvent(new Event("pointerleave"));
    await done();
    expect(told).toStrictEqual([5, null]);
  });

  it("stops once when its button goes, and only after it is gone", async () => {
    const { button, told, remove } = previewing(5);
    button.dispatchEvent(new Event("focusin"));
    await done();
    // what a browser does of a focused button being removed, before anything is told it goes
    button.dispatchEvent(new Event("focusout"));
    remove();
    expect(told, "not while it is being removed").toStrictEqual([5]);
    await done();
    expect(told).toStrictEqual([5, null]);
  });

  it("is nothing for what carries no supply on, or where nobody listens", () => {
    expect(previewsSupply(null, () => {})).toBeUndefined();
    expect(previewsSupply(undefined, () => {})).toBeUndefined();
    expect(previewsSupply(5, undefined)).toBeUndefined();
  });
});
