import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { QueueItem, QueueState } from "@/gateway/queue";

/**
 * Scheduled pushes, drip-fed pushes and timed commits, for all repositories. Plain state and what
 * follows from it; the queue view-model (`@/viewmodels/queue`) fills it.
 */
export const useQueueStore = defineStore("queue", () => {
  const state = ref<QueueState | null>(null);
  /** The item an action runs for ("clear" for Clear), so only its buttons wait. */
  const busy = ref<string | null>(null);

  const items = computed(() => state.value?.items ?? []);
  /** Items not done yet, for the badge on the Queue tab. */
  const count = computed(() => items.value.filter((i) => i.state !== "done").length);
  const waiting = computed(() => items.value.filter((i) => i.state === "pending" || i.state === "running"));
  const failed = computed(() => items.value.filter((i) => i.state === "failed"));
  const done = computed(() => items.value.filter((i) => i.state === "done"));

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

  return { state, busy, items, count, waiting, failed, done, heldBy, laterSteps, firstWaiting };
});
