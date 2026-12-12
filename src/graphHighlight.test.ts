import { describe, expect, it } from "vitest";
import type { Row } from "./api";
import { branchCommits } from "./graphHighlight";

const row = (hash: string, parents: string[]): Row => ({
  hash,
  parents,
  author: "",
  email: "",
  time: 0,
  subject: "",
  hasBody: false,
  col: 0,
  top: [],
  bottom: [],
  dottedTop: [],
  dottedBottom: [],
  refs: [],
  folded: null,
  stash: null,
});

// main: m -> a2 -> a1; feature: f2 -> f1 -> a1
const rows = [row("m", ["a2"]), row("f2", ["f1"]), row("a2", ["a1"]), row("f1", ["a1"]), row("a1", [])];

describe("branchCommits", () => {
  it("is what the branch has that the default branch does not", () => {
    expect([...branchCommits(rows, "f2", "m")].sort()).toEqual(["f1", "f2"]);
  });

  it("is the first-parent line for the default branch", () => {
    expect([...branchCommits(rows, "m", "m")].sort()).toEqual(["a1", "a2", "m"]);
  });

  it("keeps the tip of a merged branch", () => {
    expect([...branchCommits(rows, "a2", "m")]).toEqual(["a2"]);
  });
});
