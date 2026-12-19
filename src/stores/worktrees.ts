import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type { Worktree } from "@/api";
import { api } from "@/api";
import { t } from "@/i18n";
import { useDialogsStore } from "./dialogs";
import { useNoticesStore } from "./notices";
import { useOperationsStore } from "./operations";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { newest } from "@/newest";

/** The worktrees of the open repository: listing, opening, making and removing them. */
export const useWorktreesStore = defineStore("worktrees", () => {
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();

  const list = ref<Worktree[]>([]);
  const token = newest();

  /** Reloads the list; quietly empty when git cannot list them. */
  async function load() {
    const current = repos.current;
    const mine = token.begin();
    if (!current) {
      list.value = [];
      return;
    }
    try {
      const found = await api.listWorktrees(current.path);
      if (mine()) list.value = found;
    } catch {
      if (mine()) list.value = [];
    }
  }

  // A full refresh (new branch info) also reloads the worktrees and their change counts.
  watch(
    () => repo.branchInfo,
    () => void load(),
  );

  /** Only the main folder: the section says how to make one. */
  const onlyMain = computed(() => list.value.length <= 1);

  /** Branch name to the other worktree that has it checked out. */
  const byBranch = computed(() => {
    const map = new Map<string, Worktree>();
    for (const w of list.value) if (w.branch && !w.current) map.set(w.branch, w);
    return map;
  });

  /** Switches this window to the worktree; a restart reopens it too. */
  async function open(w: Pick<Worktree, "path" | "name"> & Partial<Worktree>) {
    if (w.current || w.missing) return;
    repos.rememberWorktree({ path: w.path, name: w.name });
    await repos.open({ path: w.path, name: w.name });
  }

  function create(start: string, label?: string) {
    useDialogsStore().open("worktree", { start, label });
  }

  /** Removes a worktree. One with changes lists them and asks first; a missing one is forgotten. */
  async function remove(w: Worktree) {
    const dialogs = useDialogsStore();
    const ops = useOperationsStore();
    const current = repos.current;
    if (!current || w.main || w.current) return;
    if (w.missing) {
      void ops.run((r) => api.removeWorktree(r, w.path, false));
      return;
    }
    let changes: string[] = [];
    try {
      changes = await api.worktreeChanges(w.path);
    } catch (e) {
      notices.fail(e);
      return;
    }
    const changed = changes.filter((l) => !l.startsWith("!!")).length;
    const ignoredOnly = changes.length > 0 && changed === 0;
    const force = changes.length > 0;
    const ok = await dialogs.confirm({
      title: t("worktrees.remove.title", { name: w.name }),
      message: changed
        ? t("worktrees.remove.messageChanges", { name: w.name, n: changed }, changed)
        : ignoredOnly
          ? t("worktrees.remove.messageIgnored", { name: w.name })
          : t("worktrees.remove.message", { name: w.name, path: w.path }),
      command: `git worktree remove ${force ? "--force " : ""}${w.path}`,
      confirmLabel: t(force ? "worktrees.remove.confirmChanges" : "worktrees.remove.confirm"),
      danger: true,
      lines: changes,
      note: w.branch ? t("worktrees.remove.noteBranch", { branch: w.branch }) : undefined,
    });
    if (!ok) return;
    void ops.run((r) => api.removeWorktree(r, w.path, force, changes));
  }

  function prune() {
    void useOperationsStore().run((r) => api.pruneWorktrees(r));
  }

  function reveal(w: Worktree) {
    revealItemInDir(w.path).catch((e) => notices.fail(e));
  }

  async function openInIde(w: Worktree) {
    try {
      await api.openInIde(w.path);
    } catch (e) {
      notices.fail(e);
    }
  }

  return { list, onlyMain, byBranch, load, open, create, remove, prune, reveal, openInIde };
});
