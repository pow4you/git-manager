import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { FileStatus, Suggestion } from "@/gateway/changes";
import { messageText } from "@/message";
import { useRepoStore } from "./repo";

/** The Changes view: the file selected, staging, and the commit message being written. Plain state
 * and getters; the changes view-model (`@/viewmodels/changes`) stages, suggests and keeps the
 * drafts per repository. */
export const useChangesStore = defineStore("changes", () => {
  const repo = useRepoStore();

  const summary = ref("");
  const description = ref("");
  /** The last suggestion, to tell untouched fields from edited ones. */
  const suggestion = ref<Suggestion | null>(null);

  /** The line that mentions Git Manager was taken out of the commit being written. */
  const noSupport = ref(false);

  const selectedPath = ref<string | null>(null);
  const selectedFile = computed(() => repo.files.find((f) => f.path === selectedPath.value) ?? null);
  /** Staging, a suggestion or a commit is running. */
  const busy = ref(false);
  const suggesting = ref(false);

  const stagedCount = computed(() => repo.files.filter((f) => f.staged !== "none").length);
  const allState = computed<FileStatus["staged"]>(() => {
    if (!repo.files.length || stagedCount.value === 0) return "none";
    return repo.files.every((f) => f.staged === "all") ? "all" : "partial";
  });

  /** Staging state shown right after a click, until git's answer reloads the list. Without it a
   * folder's checkbox would lag behind the files ticked inside it. */
  const pending = ref(new Map<string, FileStatus["staged"]>());

  const free = (value: string, last: string | undefined) => !value.trim() || value === last;
  /** The field is empty or still holds the last suggestion, so Suggest may fill it. */
  const summaryFree = computed(() => free(summary.value, suggestion.value?.summary));
  const descriptionFree = computed(() => free(description.value, suggestion.value?.description));

  /** What is typed; the first line is empty while there is no summary. */
  const fullMessage = computed(() => messageText({ summary: summary.value, description: description.value }));

  return {
    summary,
    description,
    suggestion,
    noSupport,
    selectedPath,
    selectedFile,
    busy,
    suggesting,
    stagedCount,
    allState,
    pending,
    summaryFree,
    descriptionFree,
    fullMessage,
  };
});
