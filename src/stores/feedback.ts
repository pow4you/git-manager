import { defineStore } from "pinia";
import { ref } from "vue";
import type { Crash } from "@/gateway/app";
import type { RecentError } from "@/feedback";

/**
 * Errors and crashes a report can include. Plain state; the app view-model records them. Nothing
 * here sends anything.
 */
export const useFeedbackStore = defineStore("feedback", () => {
  /** This session's errors, oldest first. */
  const errors = ref<RecentError[]>([]);
  /** Crashes of earlier runs, taken from disk at start. */
  const crashes = ref<Crash[]>([]);

  return { errors, crashes };
});
