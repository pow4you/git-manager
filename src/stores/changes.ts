import { defineStore } from "pinia";
import { ref, watch } from "vue";
import type { Suggestion } from "@/api";
import { useReposStore } from "./repos";

type Draft = { summary?: string; description?: string; suggested?: Suggestion | null };

/** The commit message being written, kept per repository. */
export const useChangesStore = defineStore("changes", () => {
  const repos = useReposStore();

  const summary = ref("");
  const description = ref("");
  /** The last suggestion, to tell untouched fields from edited ones. */
  const suggestion = ref<Suggestion | null>(null);

  // Drafts survive switching repos and restarting the app. The suggestion is saved with them, so
  // it is still known afterwards which fields hold it untouched.
  const key = () => `draft:${repos.current?.path ?? ""}`;
  watch(
    () => repos.current?.path,
    () => {
      let saved: Draft = {};
      try {
        saved = JSON.parse(localStorage.getItem(key()) ?? "{}") as Draft;
      } catch {
        /* A broken draft starts empty. */
      }
      summary.value = saved.summary ?? "";
      description.value = saved.description ?? "";
      suggestion.value = saved.suggested ?? null;
    },
    { immediate: true },
  );
  watch([summary, description, suggestion], () => {
    if (summary.value || description.value) {
      const draft: Draft = { summary: summary.value, description: description.value, suggested: suggestion.value };
      localStorage.setItem(key(), JSON.stringify(draft));
    } else {
      localStorage.removeItem(key());
    }
  });

  /** The message as git takes it: summary, blank line, description. */
  function fullMessage() {
    return description.value.trim() ? `${summary.value.trim()}\n\n${description.value.trim()}` : summary.value.trim();
  }

  /** After committing or queueing "Commit later": the message went with it. */
  function clearMessage() {
    summary.value = "";
    description.value = "";
    suggestion.value = null;
  }

  return { summary, description, suggestion, fullMessage, clearMessage };
});
