import { defineStore } from "pinia";
import { ref } from "vue";
import { api, errorText } from "@/api";
import { useFeedbackStore } from "./feedback";

/** A button shown next to one notice, and only while that notice is. */
export interface NoticeAction {
  for: string;
  label: string;
  run: () => void;
}

/** The error bar and the notice bar under the toolbar. */
export const useNoticesStore = defineStore("notices", () => {
  const error = ref<string | null>(null);
  /** When the error was shown (ms), so the Git log can find the command behind it. */
  const errorAt = ref(0);
  const notice = ref<string | null>(null);
  /** "Open on GitHub" next to the notice. */
  const url = ref<string | null>(null);
  const action = ref<NoticeAction | null>(null);

  /** Shows a notice; an empty message clears it. */
  function say(message: string | null, opts: { url?: string | null; action?: Omit<NoticeAction, "for"> } = {}) {
    notice.value = message || null;
    url.value = opts.url ?? null;
    if (message && opts.action) action.value = { for: message, ...opts.action };
  }

  /** Shows an error: a message, or anything thrown by the backend. */
  function fail(e: unknown) {
    error.value = errorText(e);
    errorAt.value = Date.now();
    // Every error the user sees also goes to the log file.
    void api.logFrontend("error", error.value);
    useFeedbackStore().recordError(error.value, "shown");
  }

  function clearError() {
    error.value = null;
  }

  function dismissNotice() {
    notice.value = null;
    url.value = null;
  }

  function clear() {
    error.value = null;
    dismissNotice();
  }

  return { error, errorAt, notice, url, action, say, fail, clearError, dismissNotice, clear };
});
