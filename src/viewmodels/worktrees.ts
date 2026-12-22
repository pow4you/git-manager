// View-model: worktrees. Reads the worktrees store first, asks the backend (`@/gateway/worktrees`)
// when it has to, and writes what comes back into the worktrees store. Views read this, never the store.
import { defineStore } from "pinia";
import { computed, watch } from "vue";
import type { Branch } from "@/gateway/branches";
import type { Worktree } from "@/gateway/worktrees";
import { worktreesApi } from "@/gateway/worktrees";
import { t } from "@/i18n";
import { newest } from "@/newest";
import { filterList } from "@/stores/sidebar";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import { useWorktreesStore } from "@/stores/worktrees";
import { useAppVM } from "./app";
import { useRepositoriesVM } from "./repositories";
import { useHistoryVM } from "./history";
import { useSyncVM } from "./sync";
import { useRewriteVM } from "./rewrite";

/** Where New worktree starts: the branch or commit, and whether git needs a new branch for it. */
export interface WorktreeStart {
  local: Branch | undefined;
  remote: Branch | undefined;
  /** A local branch checked out here or in another worktree: git needs a new branch. */
  taken: boolean;
  /** A remote branch with no local branch of that name yet. */
  remoteOnly: boolean;
}

export const useWorktreesVM = defineStore("worktreesVM", () => {
  const worktrees = useWorktreesStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();
  const sections = useSidebarSectionsStore();

  const token = newest();

  // ---- reading -------------------------------------------------------------------------------

  /** Reloads the list; quietly empty when git cannot list them. */
  async function load() {
    const current = repos.current;
    const mine = token.begin();
    if (!current) {
      worktrees.list = [];
      return;
    }
    try {
      const found = await worktreesApi.listWorktrees(current.path);
      if (mine()) worktrees.list = found;
    } catch {
      if (mine()) worktrees.list = [];
    }
  }

  // With new branch info, and after every look at everything: their change counts are not saved.
  watch(
    () => [repo.branchInfo, repo.checked],
    () => void load(),
  );

  // ---- state for views -----------------------------------------------------------------------

  const list = computed(() => worktrees.list);
  const onlyMain = computed(() => worktrees.onlyMain);
  const byBranch = computed(() => worktrees.byBranch);
  /** The worktrees the sidebar filter lets through. */
  const shown = computed(() => filterList(sections.filter, worktrees.list, (w) => `${w.name} ${w.branch ?? ""}`));
  /** The sidebar filter has text, so an empty list means no matches. */
  const filtering = computed(() => !!sections.filter.trim());
  /** Worktrees whose folder is gone; a button in the header forgets them. */
  const missing = computed(() => worktrees.list.filter((w) => w.missing).length);
  /** A new worktree starts from the checked-out branch (or commit). */
  const start = computed(() => repo.branchInfo?.head ?? repo.branchInfo?.headHash ?? null);

  /** The other worktree a local branch is checked out in, if any. */
  function elsewhere(branch: Branch): Worktree | undefined {
    return branch.kind === "local" ? worktrees.byBranch.get(branch.branch) : undefined;
  }

  /** A worktree row's tooltip: its folder, its branch, and what double-click does. */
  function title(w: Worktree): string {
    return [
      w.path,
      w.branch ? t("sidebar.worktree.onBranch", { branch: w.branch }) : t("sidebar.worktree.detached"),
      w.current ? t("sidebar.worktree.current") : t("sidebar.worktree.openHint"),
    ].join("\n");
  }

  /** Whether the worktree's commit is among the loaded History rows. */
  function inGraph(w: Worktree) {
    return !!w.head && !!repo.graph?.rows.some((r) => r.hash === w.head);
  }

  /** Its uncommitted files as git lists them, without the ignored ones; none when it cannot be read. */
  async function changesOf(path: string): Promise<string[]> {
    try {
      return (await worktreesApi.worktreeChanges(path)).filter((l) => !l.startsWith("!!"));
    } catch {
      return [];
    }
  }

  // ---- commands ------------------------------------------------------------------------------

  /** Shows the worktree's commit in History when it is loaded. */
  function show(w: Worktree) {
    if (w.head && inGraph(w)) useHistoryVM().selectAndReveal(w.head);
  }

  /** Switches this window to the worktree; a restart reopens it too. */
  async function open(w: Pick<Worktree, "path" | "name"> & Partial<Worktree>) {
    if (w.current || w.missing) return;
    useRepositoriesVM().rememberWorktree({ path: w.path, name: w.name });
    await useRepositoriesVM().open({ path: w.path, name: w.name });
  }

  /** Opens New worktree from a branch, tag or commit. */
  function create(start: string, label?: string) {
    useDialogsStore().open("worktree", { start, label });
  }

  /** Removes a worktree. One with changes lists them and asks first; a missing one is forgotten. */
  async function remove(w: Worktree) {
    const dialogs = useDialogsStore();
    const current = repos.current;
    if (!current || w.main || w.current) return;
    if (w.missing) {
      void useRewriteVM().run((r) => worktreesApi.removeWorktree(r, w.path, false));
      return;
    }
    let changes: string[] = [];
    try {
      changes = await worktreesApi.worktreeChanges(w.path);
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
    void useRewriteVM().run((r) => worktreesApi.removeWorktree(r, w.path, force, changes));
  }

  /** Forgets the worktrees whose folder is gone. */
  function prune() {
    void useRewriteVM().run((r) => worktreesApi.pruneWorktrees(r));
  }

  const openInIde = (w: Worktree) => useAppVM().openInIde(w.path);
  const openInTerminal = (w: Worktree) => useAppVM().openInTerminal(w.path);
  const openFolder = (w: Worktree) => useAppVM().openFolder(w.path);

  // ---- for New worktree ----------------------------------------------------------------------

  /** What New worktree starts from: the local or remote branch named `start`, if it is one. */
  function startOf(start: string): WorktreeStart {
    const branches = repo.branchInfo?.branches ?? [];
    const local = branches.find((b) => b.kind === "local" && b.branch === start);
    const remote = branches.find((b) => b.kind === "remote" && b.name === start);
    return {
      local,
      remote,
      taken: !!local && (local.isHead || worktrees.byBranch.has(start)),
      remoteOnly: !!remote && !branches.some((b) => b.kind === "local" && b.branch === remote.branch),
    };
  }

  /** The folder a worktree named `name` gets by default; null without a repository. */
  async function defaultPath(name: string): Promise<string | null> {
    const current = repos.current;
    if (!current) return null;
    return worktreesApi.worktreeDefaultPath(current.path, name);
  }

  /** Makes the worktree, with a new branch when one is named. Git's answer, or null without a repository. */
  async function add(path: string, start: string, newBranch: string | null): Promise<string | null> {
    const current = repos.current;
    if (!current) return null;
    return worktreesApi.addWorktree(current.path, path, start, newBranch);
  }

  /** After New worktree closed: says what happened, and opens the new worktree when asked. */
  async function added(message: string, path: string, openAfter: boolean) {
    notices.clearError();
    notices.say(message);
    if (!openAfter) return;
    await useSyncVM().settled();
    const made = worktrees.list.find((w) => w.path.replace(/\\/g, "/") === path.replace(/\\/g, "/"));
    await open(made ?? { path, name: path.split(/[\\/]/).pop() ?? path });
  }

  return {
    list,
    onlyMain,
    byBranch,
    shown,
    filtering,
    missing,
    start,
    elsewhere,
    title,
    inGraph,
    changesOf,
    load,
    show,
    open,
    create,
    remove,
    prune,
    openInIde,
    openInTerminal,
    openFolder,
    startOf,
    defaultPath,
    add,
    added,
  };
});
