import { describe, expect, it } from "vitest";
import type { MenuEntry } from "./types";
import { flatten, tidy, wrapRuns } from "./types";

const noop = () => {};

describe("menu helpers", () => {
  const items: MenuEntry[] = [
    "separator",
    { label: "Reset", variants: [{ label: "Soft", run: noop }, { label: "Hard", run: noop, disabled: "no" }] },
    "separator",
    "separator",
    { label: "Check out", submenu: [{ label: "main", run: noop }] },
    { label: "Gone", run: noop, disabled: "why" },
    "separator",
  ];

  it("tidies separators", () => {
    expect(tidy(items).filter((i) => i === "separator")).toHaveLength(1);
  });

  it("flattens variants and submenus into entries of their own", () => {
    expect(flatten(items).map((a) => a.label)).toEqual(["Reset: Soft", "Check out: main"]);
  });

  it("wraps every action", () => {
    const calls: string[] = [];
    const wrapped = wrapRuns(items, (run) => () => (calls.push("wrap"), run()));
    for (const a of flatten(wrapped)) a.run();
    expect(calls).toEqual(["wrap", "wrap"]);
  });
});
