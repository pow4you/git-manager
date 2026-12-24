import { describe, expect, it } from "vitest";
import type { Row } from "./gateway/history";
import { rowLabel } from "./graphLabel";

const row = (over: Partial<Row>): Row => ({
  hash: "abcdef1234567890", parents: ["1"], author: "Lea", email: "", time: Date.now() / 1000 - 7200, subject: "Add the menu",
  hasBody: false, col: 1, top: [], bottom: [], dottedTop: [], dottedBottom: [], refs: [], folded: null, stash: null, ...over,
});

describe("rowLabel", () => {
  it("says the message, then author, age, hash and lane", () => {
    expect(rowLabel(row({}))).toBe("Add the menu, by Lea, 2 hours ago, commit abcdef1, lane 2");
  });

  it("names branches, tags and state", () => {
    const refs: Row["refs"] = [
      { kind: "head", name: "main" },
      { kind: "remote", name: "origin/main" },
      { kind: "tag", name: "v1.0.0" },
    ] as Row["refs"];
    const label = rowLabel(row({ refs, parents: ["1", "2"], folded: 3 }), { unpushed: true });
    expect(label).toContain("checked-out branch main, also on origin/main, tag v1.0.0, merge, folded, hides 3 commits, not pushed yet");
  });

  it("has words of its own for uncommitted changes and stashes", () => {
    expect(rowLabel(row({}), { workTree: true, changes: 1 })).toBe("Uncommitted changes, 1 file");
    const stash = rowLabel(row({ stash: { name: "stash@{0}", branch: null }, parents: ["1", "2"], author: "" }));
    expect(stash).not.toContain("by ");
    expect(stash).toContain("stash stash@{0}");
    expect(stash).not.toContain("merge");
  });
});
