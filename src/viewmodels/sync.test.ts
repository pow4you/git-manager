import { createPinia, setActivePinia } from "pinia";
import { beforeEach, expect, it, vi } from "vitest";
import { nextTick } from "vue";
import type { Answer, Looked, StateChange, StateDomain } from "@/gateway/saved";

// What the stores need of a browser when they load.
vi.hoisted(() => {
  const items = new Map<string, string>();
  vi.stubGlobal("localStorage", { getItem: (k: string) => items.get(k) ?? null, setItem: (k: string, v: string) => items.set(k, v), removeItem: (k: string) => items.delete(k) });
  vi.stubGlobal("window", { addEventListener: () => {}, removeEventListener: () => {} });
});

// The backend: the version of each part, and what the window asked for.
const truth: Record<StateDomain, number> = { branches: 1, graph: 1, status: 1, operation: 1, stashes: 1 };
const asked: StateDomain[] = [];
let look = 0;
let send: (c: StateChange) => void = () => {};
// What a pull would run into, and the pulls that ran.
let conflicts: string[] = [];
const pulled: string[] = [];
// Pulling a branch that is not checked out, and what ran.
let pullWorks = true;
const steps: string[] = [];
const applied: [string, boolean][] = [];
const answer = <T>(domain: StateDomain, value: T) => (_path: string, since?: number): Promise<Answer<T>> => {
  asked.push(domain);
  return Promise.resolve({ version: truth[domain], stale: since === 0, value });
};

vi.mock("@/theme", async () => {
  const plain = (await import("@/persisted")).text;
  return { THEME_KEY: "theme", PALETTE_KEY: "palette", themeCodec: plain, paletteCodec: plain };
});
vi.mock("@/gateway/sync", () => ({
  syncApi: {
    lookAgain: async (): Promise<Looked> => ({ look: ++look, versions: { ...truth } }),
    settled: async (): Promise<Looked> => ({ look, versions: { ...truth } }),
    stashList: (path: string, since?: number) => answer("stashes", [])(path, since),
    watchRepo: async () => {},
    pullCheck: async () => ({ branch: "main", other: "origin/main", ahead: 1, behind: 2, conflicts }),
    pullBranch: async (_path: string, branch: string) => {
      steps.push(`pull ${branch}`);
      if (!pullWorks) throw "no network";
      return "Pulled";
    },
    pull: async (_path: string, mode: string) => (pulled.push(mode), "Pulled"),
    unwatchRepo: async () => {},
    stashSave: async (_path: string, message: string) => ({ hash: "abc", message }),
    stashApply: async (_path: string, hash: string, pop: boolean) => void applied.push([hash, pop]),
  },
  syncEvents: {
    stateChanged: async (handler: (c: StateChange) => void) => ((send = handler), () => {}),
  },
}));
vi.mock("./branches", () => ({ useBranchesVM: () => ({ loadBranchInfo: answer("branches", null), applyBranchInfo: () => {}, leaveDetached: async () => true, switchBranch: async (_path: string, branch: string) => void steps.push(`switch ${branch}`) }) }));
vi.mock("./history", () => ({ useHistoryVM: () => ({ loadGraphPage: answer("graph", null), applyGraphPage: () => {}, resetGraph: () => {} }) }));
vi.mock("./changes", () => ({ useChangesVM: () => ({ loadStatus: answer("status", []) }) }));
vi.mock("./rewrite", () => ({ useRewriteVM: () => ({ loadOperationState: answer("operation", null), applyOperation: () => {}, setBusy: () => {}, run: async (f: (r: string) => Promise<unknown>) => f(repo).catch(() => {}) }) }));
vi.mock("./forge", () => ({ useForgeVM: () => ({ load: async () => {}, loadIfStale: () => {} }) }));

const { useSyncVM } = await import("./sync");
const { useDialogsStore } = await import("@/stores/dialogs");
const { useNoticesStore } = await import("@/stores/notices");
const { useRepoStore } = await import("@/stores/repo");
const { useReposStore } = await import("@/stores/repos");

const repo = "/work/card";
const all = (): StateChange => ({ repo, look, versions: { ...truth } });
const settle = () => new Promise((r) => setTimeout(r));

beforeEach(async () => {
  setActivePinia(createPinia());
  useReposStore().current = { path: repo, name: "card" };
  for (const d of Object.keys(truth) as StateDomain[]) truth[d] = 1;
  look = 0;
  const sync = useSyncVM();
  sync.startAutoSync();
  await sync.refresh({ saved: true });
  asked.length = 0;
});

it("loads only what a look found different, once, however it hears of it", async () => {
  const [sync, state] = [useSyncVM(), useRepoStore()];
  const [version, checked] = [state.version, state.checked];
  truth.status = 2;
  look++;
  send(all());
  await sync.settled();
  await settle();
  expect(asked).toEqual(["status"]);
  expect([state.version, state.checked]).toEqual([version + 1, checked + 1]);
  // The watcher's echo of the same action: the files only, and they are as before.
  look++;
  send({ repo, look, versions: { status: 2, operation: 1 } });
  await settle();
  expect(asked).toEqual(["status"]);
  expect([state.version, state.checked]).toEqual([version + 2, checked + 1]);
});

it("shows nothing new under a dialog or an action, and all of it after", async () => {
  const state = useRepoStore();
  const dialogs = useDialogsStore();
  const dialog = dialogs.open("cleanup");
  truth.branches = 2;
  look++;
  send(all());
  truth.status = 2;
  look++;
  send({ repo, look, versions: { status: 2, operation: 1 } });
  await settle();
  expect(asked).toEqual([]);
  state.busy = true;
  dialogs.close(dialog);
  await nextTick();
  expect(asked).toEqual([]);
  state.busy = false;
  await settle();
  expect([...asked].sort()).toEqual(["branches", "status"]);
});

it("ignores a repository that is no longer open", async () => {
  truth.status = 2;
  look++;
  send({ ...all(), repo: "/work/other" });
  await settle();
  expect(asked).toEqual([]);
});

it("clears the error bar when an action's result shows, unless the error is its own", async () => {
  const notices = useNoticesStore();
  notices.fail("no");
  await useSyncVM().settled({ keepError: true });
  expect(notices.error).toBe("no");
  await useSyncVM().settled();
  expect(notices.error).toBe(null);
  expect(useRepoStore().loading).toBe(false);
});

it("pulls with a merge at once, and asks first when files would conflict", async () => {
  const [sync, dialogs] = [useSyncVM(), useDialogsStore()];
  pulled.length = 0;
  conflicts = [];
  await sync.pull("merge");
  expect(pulled).toEqual(["merge"]);
  expect(dialogs.stack).toEqual([]);
  conflicts = ["a.txt"];
  await sync.pull("merge");
  expect(pulled).toEqual(["merge"]);
  expect(dialogs.stack).toMatchObject([{ kind: "sync", mode: "pull" }]);
});

it("brings stashed changes back when what they were stashed for fails, and keeps the error", async () => {
  const [sync, dialogs, notices] = [useSyncVM(), useDialogsStore(), useNoticesStore()];
  vi.spyOn(dialogs, "confirm").mockResolvedValue(true);
  applied.length = 0;
  await sync.offerStash("pulling", async () => (notices.fail("no network"), false));
  expect(applied).toEqual([["abc", true]]);
  expect([notices.error, notices.errorNote]).toEqual(["no network", "Everything is as it was before."]);
  // When it worked they stay stashed, and the notice offers them.
  notices.clearError();
  await sync.offerStash("pulling", async () => true);
  expect(applied.length).toBe(1);
  expect(notices.action?.label).toBe("Restore stashed changes");
});

it("pulls a branch before it switches to it, and stays when the pull fails", async () => {
  steps.length = 0;
  pullWorks = true;
  await useSyncVM().pullAndSwitch("main");
  await settle();
  expect(steps).toEqual(["pull main", "switch main"]);
  steps.length = 0;
  pullWorks = false;
  await useSyncVM().pullAndSwitch("main");
  await settle();
  expect(steps).toEqual(["pull main"]);
});
