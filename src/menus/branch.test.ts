import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Branch } from "@/api";
import type { MenuEntry, MenuItem } from "./types";

// What the stores need of a browser when they load.
vi.hoisted(() => {
  vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {}, removeItem: () => {} });
  vi.stubGlobal("window", { addEventListener: () => {}, removeEventListener: () => {} });
});

const branch = (over: Partial<Branch>): Branch => ({
  name: "feat/x", fullRef: "refs/heads/feat/x", kind: "local", remote: null, branch: "feat/x", hash: "a", upstream: "origin/feat/x",
  ahead: 0, behind: 0, upstreamGone: false, isHead: false, merged: false, mergedParent: null, lastCommit: 0, ...over,
});
const theirs = (name: string) => branch({ name: `origin/${name}`, fullRef: `refs/remotes/origin/${name}`, kind: "remote", remote: "origin", branch: name, upstream: null });
const ours = (name: string, over: Partial<Branch> = {}) => branch({ name, fullRef: `refs/heads/${name}`, branch: name, upstream: `origin/${name}`, ...over });

let branches: Branch[] = [];
const did: string[] = [];
const link = (kind: string, name: string) => `https://github.com/pow4you/x/${kind}/${name}`;
vi.mock("@/viewmodels/branches", () => ({
  useBranchesVM: () => ({
    get branchInfo() {
      return { branches, head: branches.find((b) => b.isHead)?.branch ?? null, defaultBranch: "main", defaultRemoteBranch: "origin/main", parents: { "feat/x": "feat/base" }, branchOff: [] };
    },
    isFavourite: () => false,
    switchTo: (name: string) => did.push(`switch ${name}`),
  }),
}));
vi.mock("@/viewmodels/sync", () => ({ useSyncVM: () => ({ pullAndSwitch: (name: string) => did.push(`pull, switch ${name}`), pullBranch: (name: string) => did.push(`pull ${name}`) }) }));
vi.mock("@/viewmodels/forge", () => ({
  useForgeVM: () => ({ status: { repo: { remote: "origin", kind: "github", owner: "pow4you", name: "x" }, prs: [] }, pushRemote: "origin", canPublish: false, words: { forge: "GitHub", request: "pull request", sign: "#" }, webLink: link }),
}));
vi.mock("@/viewmodels/stacks", () => ({ useStacksVM: () => ({ inStack: () => true }) }));
vi.mock("@/viewmodels/changes", () => ({ useChangesVM: () => ({ absorb: { can: false } }) }));
vi.mock("@/viewmodels/history", () => ({ WORK_TREE: "0", useHistoryVM: () => ({ scope: { isHidden: () => false } }) }));
vi.mock("@/viewmodels/worktrees", () => ({ useWorktreesVM: () => ({ byBranch: new Map() }) }));
vi.mock("@/viewmodels/rewrite", () => ({ useRewriteVM: () => ({ busy: false, opBlocked: false }) }));
vi.mock("@/viewmodels/tags", () => ({ useTagsVM: () => ({ rows: [] }) }));
vi.mock("@/viewmodels/app", () => ({ useAppVM: () => ({}) }));

const { branchItems } = await import("./branch");
const { useMenuStore } = await import("@/stores/menu");

const items = (list: MenuEntry[]) => list.filter((i): i is MenuItem => i !== "separator");
const labels = (list: MenuEntry[]): unknown[] => items(list).map((i) => [i.label, i.variants?.map((v) => v.label), i.submenu && labels(i.submenu)]);
const rows = (list: MenuEntry[]): number[] => [items(list).length, ...items(list).flatMap((i) => (i.submenu ? rows(i.submenu) : []))];

beforeEach(() => {
  setActivePinia(createPinia());
  did.length = 0;
  branches = [ours("main"), theirs("main"), ours("feat/x", { isHead: true, ahead: 2 }), theirs("feat/x"), ours("feat/base"), theirs("feat/new"), ours("feat/own", { upstream: null }), theirs("feat/own")];
});

describe("the branch menu", () => {
  it("is the same for a branch and its remote branch", () => {
    for (const [here, there] of [[0, 1], [2, 3], [6, 7]]) expect(labels(branchItems(branches[there]))).toEqual(labels(branchItems(branches[here])));
  });

  it("stays short, submenus too", () => {
    for (const b of branches) expect(Math.max(...rows(branchItems(b))), b.name).toBeLessThanOrEqual(12);
    for (const b of branches) expect(Math.max(...rows(branchItems(b)).slice(1)), b.name).toBeLessThanOrEqual(6);
  });

  it("ends with Delete, for the side that was clicked", () => {
    const last = (b: Branch) => items(branchItems(b)).slice(-1)[0];
    expect(useMenuStore().defaultVariant(last(branches[0]))?.label).toBe("Local");
    expect(useMenuStore().defaultVariant(last(branches[1]))?.label).toBe("Remote");
  });

  it("pulls a branch before switching to it when it is behind", () => {
    const press = (over: Partial<Branch>) => {
      branches[0] = ours("main", over);
      useMenuStore().defaultVariant(items(branchItems(branches[0]))[0])!.run();
    };
    press({ behind: 3 });
    press({});
    press({ behind: 3, ahead: 1 });
    expect(did).toEqual(["pull, switch main", "switch main", "switch main"]);
  });
});
