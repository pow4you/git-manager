// View-model: the queue of timed pushes and commits. Reads the queue store first, asks the backend
// (`@/gateway/queue`) when it has to, and writes what comes back into the queue store. Views read
// this, never the store.
import { defineStore } from "pinia";
import { computed } from "vue";
import type { DripSource, QueueItem, QueueOutcome, QueueState } from "@/gateway/queue";
import { queueApi, queueEvents } from "@/gateway/queue";
import { t } from "@/i18n";
import { useNoticesStore } from "@/stores/notices";
import { useQueueStore } from "@/stores/queue";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";

export const useQueueVM = defineStore("queueVM", () => {
  const queue = useQueueStore();
  const notices = useNoticesStore();
  const repos = useReposStore();
  const repo = useRepoStore();

  // ---- reading -------------------------------------------------------------------------------

  async function load() {
    try {
      queue.state = await queueApi.queueList();
    } catch (e) {
      notices.fail(e);
    }
  }

  /** The queue ran something, in the background or from Run now. */
  async function ran(outcomes: QueueOutcome[]) {
    await load();
    if (!outcomes.length) return;
    const failed = outcomes.filter((o) => !o.ok);
    if (failed.length) notices.fail(t("queue.ranFailed", { label: failed[0].label, message: failed[0].message }));
    else
      notices.say(
        outcomes.length === 1
          ? t("queue.ranOne", { label: outcomes[0].label, message: outcomes[0].message })
          : t("queue.ranMany", outcomes.length),
      );
    const path = repos.current?.path.replace(/\\/g, "/");
    if (path && outcomes.some((o) => o.repo === path)) await repo.refresh();
  }

  /** Follows the background runner; returns the function that stops listening. */
  async function listenForRuns(): Promise<() => void> {
    try {
      return await queueEvents.ran((outcomes) => void ran(outcomes));
    } catch {
      return () => {}; // Not running in Tauri.
    }
  }

  // ---- state for views -----------------------------------------------------------------------

  const items = computed(() => queue.items);
  const count = computed(() => queue.count);
  const waiting = computed(() => queue.waiting);
  const failed = computed(() => queue.failed);
  const done = computed(() => queue.done);
  const busy = computed(() => queue.busy);
  const heldBy = (i: QueueItem) => queue.heldBy(i);
  const laterSteps = (i: QueueItem) => queue.laterSteps(i);
  const firstWaiting = (i: QueueItem) => queue.firstWaiting(i);

  /** When queued items run: through the system's scheduler while the app is closed, or why not. */
  const scheduler = computed(() => {
    const s = queue.state?.scheduler;
    if (!s) return "";
    if (!s.supported) return t("queue.scheduler.unsupported");
    if (s.error) return t("queue.scheduler.error", { error: s.error });
    return s.active ? t("queue.scheduler.active") : t("queue.scheduler.inactive");
  });

  /** A repository's name as the app knows it, else the last part of its path. */
  function repoName(path: string) {
    return repos.list.find((r) => r.path.replace(/\\/g, "/") === path)?.name ?? path.split("/").pop() ?? path;
  }

  // ---- commands ------------------------------------------------------------------------------

  async function act(id: string, f: () => Promise<QueueState | unknown>) {
    queue.busy = id;
    try {
      const res = await f();
      if (res && typeof res === "object" && "items" in res) queue.state = res as QueueState;
      else await load();
    } catch (e) {
      notices.fail(e);
    } finally {
      queue.busy = null;
    }
  }

  const runNow = (id: string) => act(id, () => queueApi.queueRunNow(id));
  /** Cancels an item; with `rest`, the later drip-feed steps too. */
  const cancel = (id: string, rest = false) => act(id, () => queueApi.queueCancel(id, rest));
  const clearFinished = () => act("clear", () => queueApi.queueClearFinished());

  // ---- for Schedule --------------------------------------------------------------------------

  /** The open repository's path; empty without one, which the backend refuses. */
  const repoPath = () => repos.current?.path ?? "";

  /** The branch's unpushed commits, for drip-feeding. */
  function dripSource(branch: string): Promise<DripSource> {
    return queueApi.dripSource(repoPath(), branch);
  }

  /** Pushes the whole branch at `at`. */
  async function schedulePush(branch: string, at: number) {
    queue.state = await queueApi.queuePush(repoPath(), branch, at);
  }

  /** Pushes the branch's unpushed commits one at a time, at `dues`. */
  async function scheduleDrip(branch: string, dues: number[]) {
    queue.state = await queueApi.queueDrip(repoPath(), branch, dues);
  }

  /** Commits what is staged now at `at`, with `message`. */
  async function scheduleCommit(message: string, at: number) {
    queue.state = await queueApi.queueCommit(repoPath(), message, at);
  }

  return {
    items,
    count,
    waiting,
    failed,
    done,
    busy,
    heldBy,
    laterSteps,
    firstWaiting,
    scheduler,
    repoName,
    load,
    ran,
    listenForRuns,
    runNow,
    cancel,
    clearFinished,
    dripSource,
    schedulePush,
    scheduleDrip,
    scheduleCommit,
  };
});
