import { describe, expect, it } from "vitest";
import type { Branch } from "@/gateway/branches";
import { hiddenBranches, refsOf } from "./graphScope";

const local = (branch: string, upstream: string | null = null, isHead = false) =>
  ({ kind: "local", name: branch, branch, fullRef: `refs/heads/${branch}`, upstream, isHead }) as Branch;
const remote = (branch: string) =>
  ({ kind: "remote", name: `origin/${branch}`, branch, fullRef: `refs/remotes/origin/${branch}`, upstream: null, isHead: false }) as Branch;

const main = local("main", "origin/main", true);
const feature = local("feature", "origin/feature");
// Made from origin/main and still following it.
const fresh = local("fresh", "origin/main");
const all = [main, feature, fresh, remote("main"), remote("feature"), remote("theirs")];

describe("refsOf", () => {
  it("takes a branch and the one it follows, from either side", () => {
    const both = ["refs/heads/feature", "refs/remotes/origin/feature"];
    expect(refsOf(feature, all)).toEqual(both);
    expect(refsOf(remote("feature"), all)).toEqual(both);
  });

  it("leaves an upstream of another name alone", () => {
    expect(refsOf(fresh, all)).toEqual(["refs/heads/fresh"]);
    expect(refsOf(remote("theirs"), all)).toEqual(["refs/remotes/origin/theirs"]);
  });

  it("never takes the checked-out branch", () => {
    expect(refsOf(main, all)).toEqual(["refs/remotes/origin/main"]);
    expect(refsOf(remote("main"), all)).toEqual(["refs/remotes/origin/main"]);
  });
});

describe("hiddenBranches", () => {
  it("counts a branch and its remote one once, and none that is gone or checked out", () => {
    const hidden = ["refs/remotes/origin/theirs", "refs/heads/feature", "refs/remotes/origin/feature", "refs/heads/gone", "refs/heads/main"];
    expect(hiddenBranches(hidden, all)).toEqual([
      { name: "feature", refs: ["refs/heads/feature", "refs/remotes/origin/feature"] },
      { name: "origin/theirs", refs: ["refs/remotes/origin/theirs"] },
    ]);
  });

  it("names the remote branch when only that is hidden", () => {
    expect(hiddenBranches(["refs/remotes/origin/feature"], all)).toEqual([{ name: "origin/feature", refs: ["refs/remotes/origin/feature"] }]);
  });
});
