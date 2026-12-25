import { defineStore } from "pinia";
import { ref } from "vue";
import { errorText } from "@/format";

/** A button shown next to one notice, and only while that notice is. */
export interface NoticeAction {
  for: string;
  label: string;
  run: () => void;
}

/** The error bar and the notice bar under the toolbar. The app view-model logs every error shown. */
export const useNoticesStore = defineStore("notices", () => {
  const error = ref<string | null>(null);
  /** When the error was shown (ms), so the Git log can find the command behind it. */
  const errorAt = ref(0);
  /** Counts errors shown, so the app view-model logs each one, also the same one twice. */
  const failures = ref(0);
  /** A line that goes with the error, on what became of the changes. */
  const errorNote = ref<string | null>(null);
  const notice = ref<string | null>(null);
  /** "Open on GitHub" next to the notice. */
  const url = ref<string | null>(null);
  /** The notice is about something that went wrong: red instead of green. */
  const bad = ref(false);
  const action = ref<NoticeAction | null>(null);

  /** Shows a notice; an empty message clears it. */
  function say(message: string | null, opts: { url?: string | null; action?: Omit<NoticeAction, "for">; bad?: boolean } = {}) {
    notice.value = message || null;
    url.value = opts.url ?? null;
    bad.value = opts.bad ?? false;
    if (message && opts.action) action.value = { for: message, ...opts.action };
  }

  /** Shows an error: a message, or anything thrown by the backend. */
  function fail(e: unknown) {
    error.value = errorText(e);
    errorNote.value = null;
    errorAt.value = Date.now();
    failures.value++;
  }

  /** Adds a line to the error that is shown. */
  function addNote(note: string) {
    if (error.value) errorNote.value = note;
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

  return { error, errorAt, errorNote, addNote, failures, notice, url, bad, action, say, fail, clearError, dismissNotice, clear };
});
