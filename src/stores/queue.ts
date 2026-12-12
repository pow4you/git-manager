import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { listen } from "@tauri-apps/api/event";
import type { QueueItem, QueueOutcome, QueueState } from "@/api";
import { api } from "@/api";
import { t } from "@/i18n";
import { useNoticesStore } from "./notices";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";

/** Scheduled pushes, drip-fed pushes and timed commits, for all repositories. */
export const useQueueStore = defineStore("queue", () => {
  const notices = useNoticesStore();
  const repos = useReposStore();
  const repo = useRepoStore();

  const state = ref<QueueState | null>(null);
  /** Items not done yet, for the badge on the Queue tab. */
  const count = computed(() => state.value?.items.filter((i) => i.state !== "done").length ?? 0);

  async function load() {
    try {
      state.value = await api.queueList();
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
      return await listen<QueueOutcome[]>("queue-ran", (e) => void ran(e.payload));
    } catch {
      return () => {}; // Not running in Tauri.
    }
  }

  // ----- The Queue view -----

  const items = computed(() => state.value?.items ?? []);
  const waiting = computed(() => items.value.filter((i) => i.state === "pending" || i.state === "running"));
  const failed = computed(() => items.value.filter((i) => i.state === "failed"));
  const done = computed(() => items.value.filter((i) => i.state === "done"));

  /** The item an action runs for ("clear" for Clear), so only its buttons wait. */
  const busy = ref<string | null>(null);

  /** A repository's name as the app knows it, else the last part of its path. */
  function repoName(path: string) {
    return repos.list.find((r) => r.path.replace(/\\/g, "/") === path)?.name ?? path.split("/").pop() ?? path;
  }

  /** The earlier drip-feed step an item waits for, if any. */
  function heldBy(i: QueueItem): QueueItem | undefined {
    if (!i.group) return undefined;
    return items.value.find((o) => o.group === i.group && (o.step ?? 0) < (i.step ?? 0) && o.state !== "done");
  }

  /** How many later drip-feed steps wait for an item. */
  function laterSteps(i: QueueItem) {
    return items.value.filter((o) => o.group && o.group === i.group && (o.step ?? 0) > (i.step ?? 0) && o.state !== "done")
      .length;
  }

  /** The first step of a drip-feed still waiting: the one that offers to cancel all of them. */
  function firstWaiting(i: QueueItem) {
    return !!i.group && i.step === Math.min(...waiting.value.filter((o) => o.group === i.group).map((o) => o.step ?? 0));
  }

  async function act(id: string, f: () => Promise<QueueState | unknown>) {
    busy.value = id;
    try {
      const res = await f();
      if (res && typeof res === "object" && "items" in res) state.value = res as QueueState;
      else await load();
    } catch (e) {
      notices.fail(e);
    } finally {
      busy.value = null;
    }
  }

  const runNow = (id: string) => act(id, () => api.queueRunNow(id));
  /** Cancels an item; with `rest`, the later drip-feed steps too. */
  const cancel = (id: string, rest = false) => act(id, () => api.queueCancel(id, rest));
  const clearFinished = () => act("clear", () => api.queueClearFinished());

  return {
    state,
    count,
    load,
    ran,
    listenForRuns,
    items,
    waiting,
    failed,
    done,
    busy,
    repoName,
    heldBy,
    laterSteps,
    firstWaiting,
    runNow,
    cancel,
    clearFinished,
  };
});
