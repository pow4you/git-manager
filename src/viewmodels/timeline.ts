// The timeline's part of the undo view-model (`useUndoVM().timeline`): every moment the repository
// went through, and what can come back. Reading goes to the dialog that asked; what brings
// something back runs like any other action that changes the repository, so the result shows and
// Undo takes it back.
import type { Comeback } from "@/timeline";
import type { undoApi } from "@/gateway/undo";
import { t } from "@/i18n";
import { useDialogsStore } from "@/stores/dialogs";
import { useReposStore } from "@/stores/repos";
import { useSettingsStore } from "@/stores/settings";
import { useRewriteVM } from "./rewrite";

export function timelinePart(api: typeof undoApi) {
  const path = () => useReposStore().current?.path ?? "";
  const run = (action: (repo: string) => Promise<string>, stashAs?: string) => useRewriteVM().run(action, stashAs);

  /** Everything the Archive has, whatever the sidebar's filter shows. */
  const archived = () => api.archiveList(path(), useSettingsStore().values.archiveDays);

  /** A lost commit gets a branch through the dialog, as detached work does; the rest comes back. */
  async function bringBack(c: Comeback) {
    if (c.kind === "commit" || c.kind === "detached") {
      useDialogsStore().open("branch", { mode: "create", start: c.item.hash });
      return;
    }
    await run((r) => (c.from === "archive" ? api.archiveRestore(r, c.item.refName) : api.lostRestore(r, c.item.hash)));
  }

  return {
    list: () => api.timelineList(path()),
    at: (id: string) => api.timelineAt(path(), id),
    setUntracked: (on: boolean) => api.timelineUntracked(path(), on),
    archived,
    /** `deep`: also what nothing points to at all, which takes longer. */
    lost: (deep: boolean) => api.lostList(path(), deep),
    restoreAll: (id: string) => run((r) => api.timelineRestore(r, id)),
    restoreBranch: (id: string, name: string) => run((r) => api.timelineRestoreBranch(r, id, name)),
    restoreWork: (id: string) => run((r) => api.timelineRestoreWork(r, id), t("operations.what.bringingBack")),
    bringBack,
  };
}
