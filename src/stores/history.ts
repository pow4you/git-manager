import { defineStore } from "pinia";
import { ref, watch } from "vue";
import type { Branch, CommitDetail } from "@/api";
import { api, WORK_TREE } from "@/api";
import { t } from "@/i18n";
import { useNoticesStore } from "./notices";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { useUiStore } from "./ui";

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

  let token = 0;
  async function select(hash: string | null, opts: { reload?: boolean } = {}) {
    selected.value = hash;
    const current = repos.current;
    if (!hash || !current || hash === WORK_TREE) {
      token++;
      detail.value = null;
      loading.value = false;
      return;
    }
    if (detail.value?.hash === hash && !opts.reload) return;
    const mine = ++token;
    loading.value = true;
    try {
      const d = await api.commitDetail(current.path, hash);
      if (mine === token) detail.value = d;
    } catch (e) {
      if (mine === token) {
        detail.value = null;
        notices.fail(e);
      }
    } finally {
      if (mine === token) loading.value = false;
    }
  }

  function selectAndReveal(hash: string) {
    void select(hash);
    reveal.value = { hash };
  }

  /** A branch clicked in the sidebar: History, with its tip selected. */
  function showBranch(b: Branch) {
    useUiStore().show("history");
    if (repo.graph?.rows.some((r) => r.hash === b.hash)) selectAndReveal(b.hash);
    else notices.fail(t("history.olderThanLoaded", { branch: b.name }));
  }

  /** Selects the checked-out commit, reloading its details (after committing). */
  function selectHead() {
    const head = repo.branchInfo?.headHash;
    if (head) void select(head, { reload: true });
  }

  function reset() {
    token++;
    selected.value = null;
    detail.value = null;
    loading.value = false;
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

  return { selected, detail, loading, reveal, scrollTop, select, selectAndReveal, showBranch, selectHead, reset };
});
