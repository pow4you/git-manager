import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { ChangeId, CommitDetail, GraphMarks } from "@/gateway/history";
import type { CommitFileRef } from "@/composables/useDiff";
import { branchCommits } from "@/graphHighlight";
import { useRepoStore } from "./repo";

/**
 * The commit selected in the graph and its details, the file previewed below the graph, and the
 * branch under the mouse. Plain state and getters; the history view-model (`@/viewmodels/history`)
 * selects, loads and previews.
 */
export const useHistoryStore = defineStore("history", () => {
  const repo = useRepoStore();

  const selected = ref<string | null>(null);
  const detail = ref<CommitDetail | null>(null);
  const loading = ref(false);
  /** Unpushed, landed and rewritten commits, while the graph shows only this branch. */
  const marks = ref<GraphMarks | null>(null);
  /** The change the selected commit is a version of. */
  const change = ref<ChangeId | null>(null);
  /** Commits whose change went different ways. */
  const diverged = ref<string[]>([]);
  /** Asks the graph to scroll to a commit; a new object each time. */
  const reveal = ref<{ hash: string } | null>(null);
  /** Asks the graph to scroll back to the top; bumped on every request. */
  const scrollTop = ref(0);

  /** The hovered branch: a local name (`main`) or a remote one (`origin/main`). */
  const hovered = ref<string | null>(null);
  /** The hovered branch's commits, highlighted in the graph. */
  const highlighted = computed<Set<string> | null>(() => {
    const name = hovered.value;
    const rows = repo.graph?.rows;
    const info = repo.branchInfo;
    if (!name || !rows || !info) return null;
    const b =
      info.branches.find((x) => x.kind === "local" && x.branch === name) ??
      info.branches.find((x) => x.kind === "remote" && x.name === name);
    if (!b) return null;
    const def = info.defaultBranch ? info.branches.find((x) => x.kind === "local" && x.branch === info.defaultBranch) : null;
    return branchCommits(rows, b.hash, def?.hash ?? null);
  });

  /** A file of the selected commit, shown below the graph. */
  const preview = ref<CommitFileRef | null>(null);
  /** Path of the uncommitted file previewed while the work tree row is selected. */
  const workTreePreview = ref<string | null>(null);
  const workTreeFile = computed(() => repo.files.find((f) => f.path === workTreePreview.value) ?? null);
  const previewOpen = computed(() => !!preview.value || !!workTreeFile.value);

  return { selected, detail, loading, marks, change, diverged, reveal, scrollTop, hovered, highlighted, preview, workTreePreview, workTreeFile, previewOpen };
});
