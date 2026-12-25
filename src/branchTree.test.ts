import { describe, expect, it } from "vitest";
import type { Branch } from "./api";
import { branchTree, nameInFolder } from "./branchTree";

describe("nameInFolder", () => {
  it("puts the branch's last name part under the folder", () => {
    expect(nameInFolder("M25", "claude")).toBe("claude/M25");
    expect(nameInFolder("feat/login", "claude/wip")).toBe("claude/wip/login");
  });

  it("moves a branch to the top level", () => {
    expect(nameInFolder("claude/M25", "")).toBe("M25");
  });
});

describe("branchTree", () => {
  const list = (...names: string[]) => names.map((branch) => ({ branch, fullRef: `refs/heads/${branch}` }) as Branch);
  const shown = (names: string[], parents: Record<string, string>) =>
    branchTree(list(...names), "local", parents, new Set()).map((r) => `${"  ".repeat(r.depth)}${r.label}${r.kind === "folder" ? "/" : ""}`);

  it("does not repeat the folder for a stack inside it", () => {
    const parents = { "stack/one": "main", "stack/two": "stack/one", "stack/three": "stack/two" };
    expect(shown(["main", "stack/one", "stack/two", "stack/three"], parents)).toEqual(["main", "  stack/", "    one", "      two", "        three"]);
  });

  it("shows the folder of a branch that is in another one than its parent", () => {
    expect(shown(["feat/base", "fix/a", "feat/b"], { "fix/a": "feat/base", "feat/b": "feat/base" })).toEqual(["feat/", "  base", "    fix/", "      a", "    b"]);
  });

  it("shows every branch once when the parents go in a circle", () => {
    expect(shown(["x/a", "x/b"], { "x/a": "x/b", "x/b": "x/a" })).toEqual(["x/", "  a", "    b", "  b"].slice(0, 3));
  });
});
