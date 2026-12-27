import { describe, expect, it } from "vitest";

import { DEFAULT_SCRIPTS } from "./scripts";

// a folder that is not where it is looked for bundles nothing, and nothing says so before a game is started
describe("the default scripts", () => {
  const hooks = { ai: "fn plan(", scenario: "fn nation(", alerts: "fn alerts(" };

  it.each(DEFAULT_SCRIPTS)("has the files of the $kind script, in alphabetical order", ({ kind, files }) => {
    expect(files.filter(({ source }) => source.includes(hooks[kind]))).toHaveLength(1);

    const names = files.map(({ name }) => name);
    expect(names.length).toBeGreaterThan(1);
    expect(names.every((name) => /^\w+\.rhai$/.test(name))).toBe(true);
    expect(names).toEqual([...names].sort());
  });
});
