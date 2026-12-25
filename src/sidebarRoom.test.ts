import { describe, expect, it } from "vitest";
import type { Room } from "./sidebarRoom";
import { localHeight, openSections } from "./sidebarRoom";

const ORDER = ["local", "remote", "pulls", "worktrees", "tags"] as const;
type Id = (typeof ORDER)[number];
const room = (more: Partial<Room<Id>>): Room<Id> => ({
  order: ORDER,
  rows: { local: 4, remote: 4, pulls: 2, worktrees: 1, tags: 30 },
  opened: [],
  closed: [],
  height: 600,
  row: 27,
  ...more,
});
const open = (more: Partial<Room<Id>>) => [...openSections(room(more))];

describe("openSections", () => {
  it("opens what fits whole, the most important first", () => {
    expect(open({})).toEqual(["local", "remote", "pulls", "worktrees"]);
    expect(open({ height: 2000 })).toEqual([...ORDER]);
    expect(open({ height: 400 })).toEqual(["local", "remote"]);
  });

  it("keeps only the branches open in a big repository", () => {
    expect(open({ rows: { local: 60, remote: 400, pulls: 2, worktrees: 1, tags: 30 } })).toEqual(["local", "remote"]);
  });

  it("folds the remote branches too when there is no room for a few rows of both", () => {
    expect(open({ height: 300 })).toEqual(["local"]);
  });

  it("shows local and remote before anything is measured", () => {
    expect(open({ height: 0 })).toEqual(["local", "remote"]);
  });

  it("keeps what was chosen, and makes room for it", () => {
    expect(open({ height: 420, opened: ["tags"] })).toEqual(["local", "tags"]);
    expect(open({ closed: ["local", "pulls"] })).toEqual(["remote", "worktrees"]);
  });

  it("shows the newest pipelines in a big repository too, but not without room", () => {
    const big = { order: ["local", "remote", "pulls", "pipelines", "tags"], rows: { local: 60, remote: 400, pulls: 9, pipelines: 20, tags: 30 }, opened: [], closed: [], row: 27 };
    expect([...openSections({ ...big, height: 600 })]).toEqual(["local", "remote", "pipelines"]);
    expect([...openSections({ ...big, height: 400 })]).toEqual(["local", "remote"]);
    expect([...openSections({ ...big, height: 600, closed: ["pipelines"] })]).toEqual(["local", "remote"]);
    expect([...openSections({ ...big, height: 600, rows: { ...big.rows, pipelines: 0 } })]).toEqual(["local", "remote"]);
  });

  it("leaves an empty section folded", () => {
    expect(open({ rows: { local: 1, remote: 1, pulls: 0, worktrees: 1 } })).toEqual(["local", "remote", "worktrees"]);
  });
});

describe("localHeight", () => {
  const big = { rows: { local: 60, remote: 400 } };

  it("gives the local branches more than half when there are too many of both", () => {
    const r = room(big);
    const px = localHeight(r, openSections(r));
    expect(px).toBeGreaterThan(600 * 0.35);
    expect(px).toBeLessThan(600 * 0.6);
  });

  it("never asks for more than their rows need", () => {
    const r = room({ height: 2000 });
    expect(localHeight(r, openSections(r))).toBe(5 * 27 + 12);
  });
});
