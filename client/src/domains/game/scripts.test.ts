import { describe, expect, it } from "vitest";

import { DEFAULT_SCRIPTS } from "./scripts";

// a folder that is not where it is looked for bundles nothing, and nothing says so before a game is started
describe("the default scripts", () => {
  const modules = DEFAULT_SCRIPTS.filter(({ kind }) => kind === "module").map(({ name }) => name);

  it.each([
    { kind: "ai", hook: "fn plan(" },
    { kind: "raiders", hook: "fn plan(" },
    { kind: "scenario", hook: "fn nation(" },
    { kind: "alerts", hook: "fn alerts(" },
  ])("have a single $kind script, with what the game calls", ({ kind, hook }) => {
    const called = DEFAULT_SCRIPTS.filter((script) => script.kind === kind);
    expect(called).toHaveLength(1);
    expect(called[0].source).toContain(hook);
  });

  it("are named after where they are", () => {
    expect(modules).toContain("common/map");
    expect(modules).toContain("ai/default/means");
    expect(modules.every((name) => /^\w+(\/\w+)+$/.test(name))).toBe(true);
  });

  it("have every module they import, and import every module they have", () => {
    const imported = DEFAULT_SCRIPTS.flatMap(({ source }) =>
      [...source.matchAll(/^import "([^"]+)" as \w+;$/gm)].map(([, path]) => path),
    );
    expect([...new Set(imported)].sort()).toEqual([...modules].sort());
  });
});
