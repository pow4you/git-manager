// View-model: the app: settings, IDEs, updates, the git log, feedback. Started early with Open in
// IDE, which other groups need; the rest of the group moves here with its step.
import { defineStore } from "pinia";
import { appApi } from "@/gateway/app";
import { useNoticesStore } from "@/stores/notices";

export const useAppVM = defineStore("appVM", () => {
  const notices = useNoticesStore();

  /** Opens a repository or worktree folder (and a file in it, at a line) in the chosen IDE. */
  async function openInIde(repo: string, file?: string, line?: number) {
    try {
      await appApi.openInIde(repo, file, line);
    } catch (e) {
      notices.fail(e);
    }
  }

  return { openInIde };
});
