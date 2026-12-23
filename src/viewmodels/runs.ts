// View-model: runs. Runs the repository's own test or build command on a commit (`@/gateway/runs`)
// and remembers the command per repository in the settings. It has no store: a run belongs to the
// dialog that started it.
import { defineStore } from "pinia";
import type { RunOutcome, RunProgress } from "@/gateway/runs";
import { runsApi, runsEvents } from "@/gateway/runs";
import { useNoticesStore } from "@/stores/notices";
import { useAppVM } from "./app";

export const useRunsVM = defineStore("runsVM", () => {
  /** The command last run in a repository; empty when there was none. */
  const lastCommand = (repo: string) => useAppVM().values.repoCommand?.[repo] ?? "";

  function remember(repo: string, command: string) {
    const { values, saveSettings } = useAppVM();
    if (lastCommand(repo) !== command) void saveSettings({ ...values, repoCommand: { ...values.repoCommand, [repo]: command } });
  }

  /** Runs `command` on `commit`; `onProgress` gets what it prints. Throws "Stopped." after `stop`. */
  async function run(repo: string, commit: string, command: string, onProgress: (p: RunProgress) => void): Promise<RunOutcome> {
    remember(repo, command);
    const unlisten = await runsEvents.progress(onProgress);
    try {
      return await runsApi.runOnCommit(repo, commit, command);
    } finally {
      unlisten();
    }
  }

  const stop = (repo: string) => runsApi.stopRun(repo);

  /** Deletes the folder the commands ran in; the next run makes it again. */
  async function deleteFolder(repo: string) {
    useNoticesStore().say(await runsApi.deleteRunFolder(repo));
  }

  return { lastCommand, run, stop, deleteFolder };
});
