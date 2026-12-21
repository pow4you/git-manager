import { describe, expect, it } from "vitest";
import type { Branch, BranchInfo } from "./api";
import { NO_FAVOURITES, branchComparator, isFavourite, recentBranches, toggleFavourite } from "./branchOrder";

const local = (branch: string, lastCommit: number, isHead = false): Branch => ({
  name: branch,
  fullRef: `refs/heads/${branch}`,
  kind: "local",
  remote: null,
  branch,
  hash: "0".repeat(40),
  upstream: null,
  ahead: 0,
  behind: 0,
  upstreamGone: false,
  isHead,
  merged: false,
  mergedParent: null,
  lastCommit,
});
const remote = (branch: string, lastCommit: number): Branch => ({
  ...local(branch, lastCommit),
  name: `origin/${branch}`,
  fullRef: `refs/remotes/origin/${branch}`,
  kind: "remote",
  remote: "origin",
});

const branches = [
  local("main", 100),
  local("M19", 300, true),
  local("feat/src", 200),
  local("docs/plan", 400),
  local("trunk", 50),
  remote("main", 100),
  remote("feat/src", 250),
];
const info: BranchInfo = {
  branches,
  defaultBranch: "trunk",
  defaultSource: "setting",
  defaultRemoteBranch: "origin/main",
  head: "M19",
  headHash: null,
  detachedWork: 0,
  parents: {},
  branchOff: [],
  recent: ["M19", "feat/src", "main", "gone-branch"],
  tags: [],
};
const get = (name: string) => branches.find((b) => b.name === name)!;
const names = (list: Branch[]) => list.map((b) => b.name);

describe("favourites", () => {
  it("star default branches from the start", () => {
    expect(isFavourite(get("trunk"), info, NO_FAVOURITES)).toBe(true);
    expect(isFavourite(get("main"), info, NO_FAVOURITES)).toBe(true);
    expect(isFavourite(get("origin/main"), info, NO_FAVOURITES)).toBe(true);
    expect(isFavourite(get("feat/src"), info, NO_FAVOURITES)).toBe(false);
  });

  it("keep only what differs from the defaults", () => {
    let fav = toggleFavourite(get("feat/src"), info, NO_FAVOURITES);
    expect(fav).toEqual({ starred: ["feat/src"], unstarred: [] });
    fav = toggleFavourite(get("main"), info, fav);
    expect(fav).toEqual({ starred: ["feat/src"], unstarred: ["main"] });
    expect(isFavourite(get("main"), info, fav)).toBe(false);
    fav = toggleFavourite(get("main"), info, toggleFavourite(get("feat/src"), info, fav));
    expect(fav).toEqual(NO_FAVOURITES);
  });
});

describe("branchComparator", () => {
  const fav = (b: Branch) => isFavourite(b, info, NO_FAVOURITES);
  const locals = branches.filter((b) => b.kind === "local");
  const sorted = (mode: "recent" | "committed" | "name", list = locals) =>
    names([...list].sort(branchComparator(mode, fav, info.recent)));

  it("puts favourites first, then recently checked out, then by last commit", () => {
    expect(sorted("recent")).toEqual(["main", "trunk", "M19", "feat/src", "docs/plan"]);
  });

  it("sorts by last commit", () => {
    expect(sorted("committed")).toEqual(["main", "trunk", "docs/plan", "M19", "feat/src"]);
  });

  it("sorts by name, ignoring case and reading numbers as numbers", () => {
    expect(names([local("m12", 0), local("M2", 0), local("a", 0)].sort(branchComparator("name", () => false, [])))).toEqual([
      "a",
      "M2",
      "m12",
    ]);
  });

  it("orders remote branches by last commit in recent mode", () => {
    expect(sorted("recent", branches.filter((b) => b.kind === "remote"))).toEqual(["origin/main", "origin/feat/src"]);
  });
});

describe("recentBranches", () => {
  it("lists the checked-out branch, then recent ones that still exist", () => {
    expect(names(recentBranches(info))).toEqual(["M19", "feat/src", "main"]);
    expect(names(recentBranches(info, 2))).toEqual(["M19", "feat/src"]);
  });
});
