import { describe, expect, it } from "vitest";
import { bubbles } from "./graphRefs";

describe("bubbles", () => {
  it("folds a remote branch into its local one on the same commit", () => {
    const b = bubbles([
      { name: "main", kind: "head" },
      { name: "origin/main", kind: "remote" },
      { name: "origin/other", kind: "remote" },
      { name: "v1.0", kind: "tag" },
    ]);
    expect(b.map((x) => [x.text, x.kind, x.remote])).toEqual([
      ["main", "head", "origin/main"],
      ["origin/other", "remote", null],
      ["v1.0", "tag", null],
    ]);
  });

  it("keeps a remote branch whose local one is elsewhere, and hides origin/HEAD", () => {
    const b = bubbles([
      { name: "origin/main", kind: "remote" },
      { name: "origin/HEAD", kind: "remote" },
    ]);
    expect(b.map((x) => x.text)).toEqual(["origin/main"]);
  });

  it("pairs a slashed branch name with its remote", () => {
    const b = bubbles([
      { name: "feat/x", kind: "local" },
      { name: "origin/feat/x", kind: "remote" },
    ]);
    expect(b).toHaveLength(1);
    expect(b[0].remote).toBe("origin/feat/x");
  });
});
