import { expect, it, vi } from "vitest";
import type { Since, StateDomain } from "@/gateway/saved";
import { part, shownState } from "./shownState";

/** The backend's saved answers, and what the window shows of them. */
function setup() {
  const truth: Record<StateDomain, number> = { branches: 3, graph: 5, status: 7, operation: 1, stashes: 1 };
  const screen: Partial<Record<StateDomain, string>> = {};
  const asked: [StateDomain, Since][] = [];
  let hold: Promise<void> | null = null;
  const domains = Object.keys(truth) as StateDomain[];
  const one = (d: StateDomain) =>
    part(
      async (_path, since) => {
        asked.push([d, since]);
        const version = truth[d];
        await hold;
        return { version, stale: since === 0, value: `${d} ${version}` };
      },
      (v) => (screen[d] = v),
    );
  const state = shownState(Object.fromEntries(domains.map((d) => [d, one(d)])) as Record<StateDomain, ReturnType<typeof one>>);
  /** Loads wait until the result is called. */
  const block = () => {
    let release = () => {};
    hold = new Promise((r) => (release = () => ((hold = null), r())));
    return release;
  };
  return { truth, screen, asked, state, block };
}

it("shows what was saved, then loads only the parts with another version", async () => {
  const { truth, screen, asked, state } = setup();
  expect(await state.openSaved("/r")).toBe(true);
  expect(asked.map(([, since]) => since)).toEqual([0, 0, 0, 0, 0]);
  asked.length = 0;
  await state.follow("/r", { ...truth });
  expect(asked).toEqual([]);
  truth.status = 8;
  await state.follow("/r", { ...truth });
  expect(asked).toEqual([["status", 8]]);
  expect(screen.status).toBe("status 8");
  // Heard of the same look twice.
  await state.follow("/r", { status: 8 });
  expect(asked).toHaveLength(1);
});

it("loses nothing that is told while it loads", async () => {
  const { truth, screen, asked, state, block } = setup();
  await state.openSaved("/r");
  asked.length = 0;
  const release = block();
  truth.graph = 6;
  const first = state.follow("/r", { graph: 6 });
  await vi.waitFor(() => expect(asked).toHaveLength(1));
  truth.graph = 7;
  truth.status = 8;
  const second = state.follow("/r", { graph: 7, status: 8 });
  release();
  await Promise.all([first, second]);
  expect(screen.graph).toBe("graph 7");
  expect(screen.status).toBe("status 8");
});

it("shows parts that changed together at the same time", async () => {
  const { truth, screen, state } = setup();
  await state.openSaved("/r");
  truth.branches = 4;
  truth.graph = 6;
  const done = state.follow("/r", { branches: 4, graph: 6 });
  expect([screen.branches, screen.graph]).toEqual(["branches 3", "graph 5"]);
  await done;
  expect([screen.branches, screen.graph]).toEqual(["branches 4", "graph 6"]);
});

it("asks for the true answer when git could not say, and loads a part again on request", async () => {
  const { asked, state } = setup();
  await state.openSaved("/r");
  asked.length = 0;
  await state.follow("/r", { status: 0 });
  await state.reload("/r", "graph");
  await state.reload("/r", "branches", { ask: true });
  expect(asked).toEqual([
    ["status", undefined],
    ["graph", 5],
    ["branches", undefined],
  ]);
  // Changed on screen without a load.
  asked.length = 0;
  state.outdated("operation");
  await state.follow("/r", { operation: 1 });
  expect(asked).toEqual([["operation", 1]]);
});

it("goes on after a part failed, and tries that part again with the next look", async () => {
  const { truth, state } = setup();
  let fail = true;
  const show = vi.fn();
  const own = shownState({
    ...(Object.fromEntries(Object.keys(truth).map((d) => [d, part(async () => ({ version: 1, stale: false, value: 0 }), () => {})])) as Parameters<typeof shownState>[0]),
    status: part(async () => {
      if (fail) throw new Error("gone");
      return { version: 2, stale: false, value: 0 };
    }, show),
  });
  await expect(own.follow("/r", { status: 2 })).rejects.toThrow("gone");
  fail = false;
  await own.follow("/r", { status: 2 });
  expect(show).toHaveBeenCalledTimes(1);
  state.reset();
});

it("drops what still loads for the repository before", async () => {
  const { screen, asked, state, block } = setup();
  const release = block();
  const old = state.openSaved("/old");
  await vi.waitFor(() => expect(asked).toHaveLength(5));
  state.reset();
  release();
  await old;
  expect(screen).toEqual({});
  await state.openSaved("/new");
  expect(screen.graph).toBe("graph 5");
});
