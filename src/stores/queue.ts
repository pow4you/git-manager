import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { listen } from "@tauri-apps/api/event";
import type { QueueOutcome, QueueState } from "@/api";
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

  return { state, count, load, ran, listenForRuns };
});
