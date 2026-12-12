import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type { FileStatus, Suggestion } from "@/api";
import { api } from "@/api";
import { useNoticesStore } from "./notices";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";

type Draft = { summary?: string; description?: string; suggested?: Suggestion | null };

/** The Changes view: the file selected, staging, and the commit message being written (kept per
 * repository). */
export const useChangesStore = defineStore("changes", () => {
  const repos = useReposStore();
  const repo = useRepoStore();
  const notices = useNoticesStore();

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

  // ----- Files: the one shown, and staging -----

  const selectedPath = ref<string | null>(null);
  const selectedFile = computed(() => repo.files.find((f) => f.path === selectedPath.value) ?? null);
  /** Staging, a suggestion or a commit is running. */
  const busy = ref(false);

  const stagedCount = computed(() => repo.files.filter((f) => f.staged !== "none").length);
  const allState = computed<FileStatus["staged"]>(() => {
    if (!repo.files.length || stagedCount.value === 0) return "none";
    return repo.files.every((f) => f.staged === "all") ? "all" : "partial";
  });

  // Staging state shown right after a click, until git's answer reloads the list. Without it a
  // folder's checkbox would lag behind the files ticked inside it.
  const pending = ref(new Map<string, FileStatus["staged"]>());

  // Keep the selection while files come and go; fall back to the first file.
  watch(
    () => repo.files,
    (files) => {
      if (!files.some((f) => f.path === selectedPath.value)) selectedPath.value = files[0]?.path ?? null;
      pending.value = new Map();
    },
    { immediate: true },
  );

  /** Runs a change to the work tree, then reloads. */
  async function run(action: () => Promise<unknown>) {
    busy.value = true;
    try {
      await action();
      void repo.refresh();
    } catch (e) {
      notices.fail(e);
    } finally {
      busy.value = false;
    }
  }

  /** A renamed file needs its old path in the same call so the rename stays together. */
  const withOldPaths = (files: FileStatus[]) => files.flatMap((f) => (f.oldPath ? [f.path, f.oldPath] : [f.path]));

  /** Stages or unstages files: one file, or everything below a folder of the tree. */
  function toggleFiles(paths: string[], stage: boolean) {
    const current = repos.current;
    if (!current) return;
    const wanted = new Set(paths);
    const next = new Map(pending.value);
    for (const p of wanted) next.set(p, stage ? "all" : "none");
    pending.value = next;
    const all = withOldPaths(repo.files.filter((f) => wanted.has(f.path)));
    void run(async () => {
      try {
        await (stage ? api.stageFiles(current.path, all) : api.unstageFiles(current.path, all));
      } catch (e) {
        pending.value = new Map();
        throw e;
      }
    });
  }

  function toggleAll() {
    const current = repos.current;
    if (!current) return;
    const all = withOldPaths(repo.files);
    void run(() => (allState.value === "all" ? api.unstageFiles(current.path, all) : api.stageFiles(current.path, all)));
  }

  // A suggestion describes what was staged when it was made. Once nothing is staged (committed
  // here, from the review sheet, in a terminal or another app, or unstaged), fields that still hold
  // it are cleared, so it cannot end up on other changes. Edited fields stay.
  watch(
    () => repo.version,
    () => {
      const s = suggestion.value;
      if (!s || stagedCount.value > 0) return;
      if (summary.value === s.summary) summary.value = "";
      if (description.value === s.description) description.value = "";
      suggestion.value = null;
    },
  );

  // While splitting a commit, each part starts from the original message.
  watch(
    () => [repo.op?.split?.hash, repo.files.length],
    () => {
      const s = repo.op?.split;
      if (!s || summary.value || description.value || !repo.files.length) return;
      const [first, ...rest] = s.message.split("\n");
      summary.value = first;
      description.value = rest.join("\n").trim();
    },
    { immediate: true },
  );

  // ----- Suggest: fills only fields that are empty or still hold the last suggestion -----

  const suggesting = ref(false);
  const free = (value: string, last: string | undefined) => !value.trim() || value === last;
  const summaryFree = computed(() => free(summary.value, suggestion.value?.summary));
  const descriptionFree = computed(() => free(description.value, suggestion.value?.description));

  function fill(s: Suggestion) {
    if (summaryFree.value) summary.value = s.summary;
    if (descriptionFree.value) description.value = s.description;
    suggestion.value = s;
  }

  /** A message from the staged changes. */
  async function suggest() {
    const current = repos.current;
    if (!current) return;
    suggesting.value = true;
    try {
      fill(await api.suggestMessage(current.path));
    } catch (e) {
      notices.fail(e);
    } finally {
      suggesting.value = false;
    }
  }

  /** Stages the changes that belong in the next commit, as Suggest split would cut them, in place
   * of what is staged, and fills the message fields that are free. */
  function suggestStage() {
    const current = repos.current;
    if (!current) return;
    void run(async () => fill(await api.commitPlanStage(current.path)));
  }

  return {
    summary,
    description,
    suggestion,
    fullMessage,
    clearMessage,
    selectedPath,
    selectedFile,
    busy,
    stagedCount,
    allState,
    pending,
    toggleFiles,
    toggleAll,
    suggesting,
    summaryFree,
    descriptionFree,
    suggest,
    suggestStage,
  };
});
