import { describe, expect, it } from "vitest";

import { DEFAULT_SCRIPTS } from "./scripts";

// a folder that is not where it is looked for bundles nothing, and nothing says so before a game is started
describe("the default scripts", () => {
  const hooks = { ai: "fn plan(", scenario: "fn nation(", alerts: "fn alerts(" };

  it.each(DEFAULT_SCRIPTS)("has the files of the $kind script, in alphabetical order", ({ kind, files }) => {
    if (kind !== "module") {
      expect(files.filter(({ source }) => source.includes(hooks[kind]))).toHaveLength(1);
      expect(files.length).toBeGreaterThan(1);
    }

    const names = files.map(({ name }) => name);
    expect(names.length).toBeGreaterThan(0);
    expect(names.every((name) => /^\w+\.rhai$/.test(name))).toBe(true);
    expect(names).toEqual([...names].sort());
  });

  it("have every module they import", () => {
    const modules = DEFAULT_SCRIPTS.filter(({ kind }) => kind === "module").flatMap(({ name, files }) =>
      files.map((file) => `${name}/${file.name.replace(/\.rhai$/, "")}`),
    );
    const imported = DEFAULT_SCRIPTS.flatMap(({ files }) =>
      files.flatMap(({ source }) => [...source.matchAll(/^\s*import "([^"]+)"/gm)].map(([, path]) => path)),
    );
    expect(imported).toContain("common/map");
    expect(modules).toEqual(expect.arrayContaining(imported));
  });
});
