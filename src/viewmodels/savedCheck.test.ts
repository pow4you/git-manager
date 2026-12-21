import { expect, it, vi } from "vitest";
import type { StateDomain } from "@/gateway/saved";
import { savedCheck } from "./savedCheck";

const change = (domain: StateDomain, version: number) => ({ repo: "/work/card", domain, version });
const shown = (domain: StateDomain, version: number, stale = true) => ({ domain, version, stale });

it("reloads only the parts with another version, and is done when all are checked", async () => {
  const check = savedCheck();
  const reload = vi.fn(async () => {});
  const done = vi.fn();
  check.wait([shown("branches", 3), shown("status", 5), shown("stashes", 1, false)], reload, done);
  await check.heard(change("branches", 3));
  expect(reload).not.toHaveBeenCalled();
  expect(done).not.toHaveBeenCalled();
  await check.heard(change("status", 6));
  expect(reload.mock.calls).toEqual([[change("status", 6)]]);
  expect(done).toHaveBeenCalledTimes(1);
  // Nothing waits for these any more.
  await check.heard(change("status", 7));
  await check.heard(change("stashes", 2));
  expect(reload).toHaveBeenCalledTimes(1);
  expect(done).toHaveBeenCalledTimes(1);
});

it("counts what it heard before the answers were there", async () => {
  const check = savedCheck();
  const reload = vi.fn(async () => {});
  await check.heard(change("branches", 3));
  await check.heard(change("graph", 9));
  await new Promise<void>((done) => check.wait([shown("branches", 3), shown("graph", 8)], reload, done));
  expect(reload.mock.calls).toEqual([[change("graph", 9)]]);
});

it("reloads a part git could not check", async () => {
  const check = savedCheck();
  const reload = vi.fn(async () => {});
  check.wait([shown("status", 5)], reload, () => {});
  await check.heard(change("status", 0));
  expect(reload).toHaveBeenCalledTimes(1);
});

it("is done at once when nothing shown was saved", () => {
  const done = vi.fn();
  savedCheck().wait([shown("branches", 1, false)], async () => {}, done);
  expect(done).toHaveBeenCalledTimes(1);
});
