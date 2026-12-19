import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type { Branch, CommitDetail, FileChange, FileStatus } from "@/api";
import { api, WORK_TREE } from "@/api";
import { t } from "@/i18n";
import { useNoticesStore } from "./notices";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import type { CommitFileRef } from "@/composables/useDiff";
import { branchCommits } from "@/graphHighlight";
import { useUiStore } from "./ui";
import { newest } from "@/newest";

/** The commit selected in the graph and its details. */
export const useHistoryStore = defineStore("history", () => {
  const notices = useNoticesStore();
  const repos = useReposStore();
  const repo = useRepoStore();

  const selected = ref<string | null>(null);
  const detail = ref<CommitDetail | null>(null);
  const loading = ref(false);
  /** Asks the graph to scroll to a commit; a new object each time. */
  const reveal = ref<{ hash: string } | null>(null);
  /** Asks the graph to scroll back to the top; bumped on every request. */
  const scrollTop = ref(0);

  // ----- Hover: a branch bubble or sidebar branch under the mouse highlights its commits -----

  /** The hovered branch: a local name (`main`) or a remote one (`origin/main`). */
  const hovered = ref<string | null>(null);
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

  function hover(name: string | null) {
    hovered.value = name;
  }

  // ----- Preview: a file of the selected commit, or an uncommitted file, shown below the graph -----

  const preview = ref<CommitFileRef | null>(null);
  /** Path of the uncommitted file previewed while the work tree row is selected. */
  const workTreePreview = ref<string | null>(null);
  const workTreeFile = computed(() => repo.files.find((f) => f.path === workTreePreview.value) ?? null);
  const previewOpen = computed(() => !!preview.value || !!workTreeFile.value);

  function previewFile(f: FileChange) {
    if (!detail.value) return;
    preview.value = { hash: detail.value.hash, path: f.path, oldPath: f.oldPath, status: f.status };
  }

  function previewWorkTreeFile(f: FileStatus) {
    workTreePreview.value = f.path;
  }

  function closePreview() {
    preview.value = null;
    workTreePreview.value = null;
  }

  // Another commit keeps the preview on the same file if it has it, else its first file.
  watch(detail, (d) => {
    if (!preview.value) return;
    if (!d || !d.files.length) {
      preview.value = null;
      return;
    }
    previewFile(d.files.find((f) => f.path === preview.value!.path) ?? d.files[0]);
  });
  watch(selected, (hash) => hash !== WORK_TREE && (workTreePreview.value = null));

  const token = newest();
  async function select(hash: string | null, opts: { reload?: boolean } = {}) {
    selected.value = hash;
    const current = repos.current;
    if (!hash || !current || hash === WORK_TREE) {
      token.drop();
      detail.value = null;
      loading.value = false;
      return;
    }
    if (detail.value?.hash === hash && !opts.reload) return;
    const mine = token.begin();
    loading.value = true;
    try {
      const d = await api.commitDetail(current.path, hash);
      if (mine()) detail.value = d;
    } catch (e) {
      if (mine()) {
        detail.value = null;
        notices.fail(e);
      }
    } finally {
      if (mine()) loading.value = false;
    }
  }

  function selectAndReveal(hash: string) {
    void select(hash);
    reveal.value = { hash };
  }

  /** A branch clicked in the sidebar: History, with its tip selected (loading older pages down to it). */
  async function showBranch(b: Branch) {
    useUiStore().show("history");
    if (await repo.loadUntil(b.hash)) selectAndReveal(b.hash);
    else notices.fail(t("history.olderThanLoaded", { branch: b.name }));
  }

  /** A stash clicked in the sidebar: History, with its row selected when the graph shows it. */
  function showStash(hash: string) {
    useUiStore().show("history");
    if (repo.graph?.rows.some((r) => r.hash === hash)) selectAndReveal(hash);
    else void select(hash);
  }

  /** Selects the checked-out commit, reloading its details (after committing). */
  function selectHead() {
    const head = repo.branchInfo?.headHash;
    if (head) void select(head, { reload: true });
  }

  function reset() {
    token.drop();
    selected.value = null;
    detail.value = null;
    loading.value = false;
    closePreview();
  }

  // After every reload, keep the selection while its commit is still there; else the checked-out
  // commit, else the newest.
  watch(
    () => repo.graph,
    (g) => {
      if (!g) return;
      if (selected.value && g.rows.some((r) => r.hash === selected.value)) return;
      const head = repo.branchInfo?.headHash;
      void select(head && g.rows.some((r) => r.hash === head) ? head : g.rows[0]?.hash ?? null);
    },
  );

  return {
    selected,
    detail,
    loading,
    reveal,
    scrollTop,
    hovered,
    highlighted,
    hover,
    showStash,
    preview,
    workTreePreview,
    workTreeFile,
    previewOpen,
    select,
    selectAndReveal,
    showBranch,
    selectHead,
    reset,
    previewFile,
    previewWorkTreeFile,
    closePreview,
  };
});
