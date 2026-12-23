import { describe, expect, it } from "vitest";
import type { Archived, Lost, Point } from "@/gateway/undo";
import { backLines, branchChange, byDay, comebacks, pointTitle } from "./timeline";

const point = (p: Partial<Point>): Point => ({
  id: "1",
  time: 0,
  label: "",
  kind: "app",
  head: { branch: "main", hash: "a" },
  files: 0,
  leftOut: [],
  moved: 0,
  only: null,
  next: false,
  undone: false,
  ...p,
});
const lost = (l: Partial<Lost>): Lost => ({ kind: "commit", hash: "abcdef0123", subject: "one", author: "A", time: 5, count: 1, replaced: false, ...l });
const archived = (a: Partial<Archived>): Archived => ({ kind: "branch", name: "feat", refName: "r", hash: "1", subject: "work", time: 1, ...a });

describe("pointTitle", () => {
  it("says what was done, or else what moved", () => {
    expect(pointTitle(point({ label: "Delete branch x", moved: 1, only: "x" }))).toBe("Delete branch x");
    expect(pointTitle(point({ kind: "remote", moved: 1, only: "origin/main" }))).toBe("origin/main moved");
    expect(pointTitle(point({ kind: "remote", moved: 3 }))).toBe("3 remote branches or tags moved");
    expect(pointTitle(point({ kind: "work", files: 2 }))).toBe("Uncommitted changes");
    expect(pointTitle(point({ kind: "work" }))).toBe("No uncommitted changes any more");
  });
});

describe("byDay", () => {
  it("starts a new day where the date changes", () => {
    const at = (d: number, h: number) => ({ time: new Date(2026, 0, d, h).getTime() / 1000 });
    const days = byDay([at(3, 1), at(2, 23), at(2, 1)]);
    expect(days.map((d) => d.items.length)).toEqual([1, 2]);
    expect(days[1].time).toBe(at(2, 23).time);
    expect(byDay([])).toEqual([]);
  });
});

describe("branches of a moment", () => {
  const b = (then: string | null, now: string | null, elsewhere: string | null = null) => ({ name: "x", then, now, elsewhere });
  it("tells how each differs from now", () => {
    expect([b("1", "1"), b("1", "2"), b("1", null), b(null, "2")].map(branchChange)).toEqual(["same", "moved", "gone", "new"]);
  });
  it("lists what going back does, and what stays", () => {
    expect(backLines([b("1", "1"), b("12345678", null), b(null, "2"), b("1", "2", "D:/wt")])).toEqual([
      "x comes back at 1234567",
      "x goes; the Archive keeps it",
      "x stays: another worktree has it checked out",
    ]);
  });
});

describe("comebacks", () => {
  it("is one list, newest first", () => {
    const list = comebacks([archived({ time: 9 }), archived({ kind: "stash", name: "On main: s", time: 2 })], [lost({ count: 3 })], false);
    expect(list.map((c) => [c.name, c.detail])).toEqual([
      ["feat", "work"],
      ["one", "and 2 more commits"],
      ["On main: s", ""],
    ]);
  });
  it("leaves older versions out unless asked for", () => {
    const old = lost({ replaced: true });
    expect(comebacks([], [old], false)).toEqual([]);
    expect(comebacks([], [old], true)).toHaveLength(1);
  });
});
