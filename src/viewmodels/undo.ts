// View-model: undo, redo, the Archive and the timeline (`timeline.ts`). Reads the archive store first, asks the backend
// (`@/gateway/undo`) when it has to, and writes what comes back into the archive store. Views read
// this, never the store.
import { defineStore } from "pinia";
import { computed, watch } from "vue";
import type { Archived } from "@/gateway/undo";
import { undoApi } from "@/gateway/undo";
import { relativeTime } from "@/format";
import { t } from "@/i18n";
import { newest } from "@/newest";
import { useArchiveStore } from "@/stores/archive";
import { useDialogsStore } from "@/stores/dialogs";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { filterList } from "@/stores/sidebar";
import { useSidebarSectionsStore } from "@/stores/sidebarSections";
import { useRewriteVM } from "./rewrite";
import { timelinePart } from "./timeline";

const ARCHIVE_TITLES = {
  branch: "sidebar.archive.branchTitle",
  remote: "sidebar.archive.remoteTitle",
  stash: "sidebar.archive.stashTitle",
  detached: "sidebar.archive.detachedTitle",
} as const;

export const useUndoVM = defineStore("undoVM", () => {
  const archive = useArchiveStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();
  const settings = useSettingsStore();
  const sections = useSidebarSectionsStore();

  const token = newest();

  // ---- undo and redo -------------------------------------------------------------------------

  /** What Undo would take back, as the backend names it; null when there is nothing. */
  const undoWhat = computed(() => (repos.current ? (repo.op?.undo ?? null) : null));
  /** What Redo would do again; null when there is nothing. */
  const redoWhat = computed(() => (repos.current ? (repo.op?.redo ?? null) : null));

  // Both run through rewrite's `run`, as any action that changes the repository.
  const undo = () => useRewriteVM().run(undoApi.undoLast);
  const redo = () => useRewriteVM().run(undoApi.redoLast);

  // ---- the Archive: reading ------------------------------------------------------------------

  async function loadArchive() {
    const path = repos.current?.path;
    const mine = token.begin();
    if (!path) {
      archive.items = [];
      return;
    }
    try {
      const list = await undoApi.archiveList(path, settings.values.archiveDays);
      if (mine()) archive.items = list;
    } catch {
      if (mine()) archive.items = [];
    }
  }

  /**
   * Reloads the Archive with the branches and stashes, and when the days it keeps change. Call it
   * from a component's setup: it follows for as long as that component is shown.
   */
  function followArchive() {
    watch(() => [repo.branchInfo, repo.stashes, repo.checked, settings.values.archiveDays], () => void loadArchive(), { immediate: true });
  }

  // ---- the Archive: state for views ----------------------------------------------------------

  /** The entries the sidebar filter lets through, newest first. */
  const shown = computed(() => filterList(sections.filter, archive.items, (i) => `${i.name} ${i.subject}`));
  /** The sidebar filter has text, so an empty list means no matches. */
  const filtering = computed(() => !!sections.filter.trim());

  /** An entry's tooltip: what it was, and when it was archived. */
  function title(item: Archived) {
    return t(ARCHIVE_TITLES[item.kind], { name: item.name, subject: item.subject, when: relativeTime(item.time) });
  }

  /** When it was archived, as "2 days ago". */
  function when(item: Archived) {
    return relativeTime(item.time);
  }

  /** The restore button's label: detached work gets a branch, the rest comes back. */
  function restoreLabel(item: Archived) {
    return t(item.kind === "detached" ? "sidebar.archive.makeBranch" : "sidebar.archive.restore");
  }

  // ---- the Archive: commands -----------------------------------------------------------------

  /** A branch or stash comes back as it was; detached work gets a branch through the dialog. */
  async function restore(item: Archived) {
    if (item.kind === "detached") {
      useDialogsStore().open("branch", { mode: "create", start: item.hash });
      return;
    }
    const path = repos.current?.path;
    if (!path) return;
    try {
      notices.say(await undoApi.archiveRestore(path, item.refName));
      notices.clearError();
      await loadArchive();
    } catch (e) {
      notices.fail(e);
    }
  }

  /** Removes one entry for good, after asking. */
  async function forget(item: Archived) {
    const path = repos.current?.path;
    if (!path) return;
    const ok = await useDialogsStore().confirm({
      title: t("sidebar.archive.forgetTitle", { name: item.name }),
      message: t("sidebar.archive.forgetMessage"),
      confirmLabel: t("sidebar.archive.forget"),
      danger: true,
    });
    if (!ok) return;
    try {
      notices.say(await undoApi.archiveForget(path, item.refName));
      await loadArchive();
    } catch (e) {
      notices.fail(e);
    }
  }

  return {
    timeline: timelinePart(undoApi),
    undoWhat,
    redoWhat,
    undo,
    redo,
    loadArchive,
    followArchive,
    shown,
    filtering,
    title,
    when,
    restoreLabel,
    restore,
    forget,
  };
});
