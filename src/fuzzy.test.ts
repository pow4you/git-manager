import { describe, expect, it } from "vitest";
import { fuzzyFind, parts, wordFind } from "./fuzzy";

// Branch names from this repository (2026-12-12).
const BRANCHES = [
  "commit-message-suggestions",
  "dialog-drags",
  "drag-and-drop",
  "m12-docs",
  "m13-docs",
  "m14-docs",
  "M15",
  "M18",
  "M19",
  "M20",
  "main",
  "resplit-then-merge",
  "split-into-commits",
  "spread-commit-dates",
  "suggest-branches",
  "timed-queue",
  "docs/how-to-guide",
  "docs/m16-readme-plan",
  "docs/plan-readme-5-more",
  "docs/readme-how-use-5",
  "feat/2-functions-fixture-tests",
  "feat/branch-rules-and-layouts",
  "feat/clear-untracked-abort-use",
  "feat/compiler-options-paths-tsconfig",
  "feat/doc-screenshots",
  "feat/install-mock-ipc",
  "feat/launch",
  "feat/open-new-branch-use",
  "feat/src",
  "feat/src-tauri-commit-plan",
  "legacy/splitter-v1",
  "legacy/ui-v1",
  "refactor/draft-index-nesting",
];

const find = (query: string, boost?: (b: string) => number) =>
  fuzzyFind(query, BRANCHES, { text: (b) => b, boost }).map((m) => m.item);

describe("fuzzyFind on branch names", () => {
  it("finds a branch from the first letters of its parts", () => {
    expect(find("fsrc")[0]).toBe("feat/src");
  });

  it("puts the exact name first, whatever the case", () => {
    expect(find("m19")[0]).toBe("M19");
    expect(find("main")[0]).toBe("main");
  });

  it("matches words in any order", () => {
    expect(find("readme how")[0]).toBe("docs/readme-how-use-5");
    expect(find("how readme")[0]).toBe("docs/readme-how-use-5");
  });

  it("prefers the shorter name of two that match alike", () => {
    const r = find("feat/src");
    expect(r.slice(0, 2)).toEqual(["feat/src", "feat/src-tauri-commit-plan"]);
  });

  it("lets a boost decide between equal matches", () => {
    expect(find("docs").indexOf("m13-docs")).toBeGreaterThan(find("docs").indexOf("m12-docs"));
    expect(find("docs", (b) => (b === "m13-docs" ? 0.2 : 0)).indexOf("m13-docs")).toBeLessThan(
      find("docs").indexOf("m12-docs"),
    );
  });

  it("does not make a non-match match through a boost", () => {
    expect(find("zzz", () => 1)).toEqual([]);
  });

  it("keeps every item, in order, for an empty query", () => {
    expect(find("  ")).toEqual(BRANCHES);
    expect(fuzzyFind("", BRANCHES, { text: (b) => b, limit: 2 }).map((m) => m.item)).toEqual(BRANCHES.slice(0, 2));
  });
});

describe("parts", () => {
  it("cuts a name into matched and unmatched runs", () => {
    const m = fuzzyFind("fsrc", ["feat/src"], { text: (b) => b })[0];
    const p = parts("feat/src", m.positions);
    expect(p.map((x) => x.text).join("")).toBe("feat/src");
    expect(p.filter((x) => x.hit).map((x) => x.text).join("")).toBe("fsrc");
  });
});

describe("wordFind", () => {
  const items = [{ words: "squash fixup reorder" }, { words: "dark night mode" }, {}];
  const find = (q: string) => wordFind(q, items, (i) => i.words);

  it("finds an item by the start of its other words, in any order", () => {
    expect(find("squ")).toEqual([items[0]]);
    expect(find("mode NIGHT")).toEqual([items[1]]);
  });

  it("needs every word, and two letters", () => {
    expect(find("squash dark")).toEqual([]);
    expect(find("s")).toEqual([]);
    expect(find("")).toEqual([]);
  });
});
