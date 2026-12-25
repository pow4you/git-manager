// View-model: runs. Runs the repository's own test or build command on a commit (`@/gateway/runs`)
// and remembers the command per repository in the settings; checks several commits, and finds the
// first bad one between a good and a bad commit. A run belongs to the dialog that started it; only
// the marks of a bisect are kept (the runs store), so it can go on later.
import { defineStore } from "pinia";
import type { BisectMarks, BisectStep, CheckEvent, CommitCheck, RunOutcome, RunProgress } from "@/gateway/runs";
import { runsApi, runsEvents } from "@/gateway/runs";
import { useNoticesStore } from "@/stores/notices";
import { useRunsStore } from "@/stores/runs";
import { useAppVM } from "./app";
import { useWorkVM } from "./work";

export const useRunsVM = defineStore("runsVM", () => {
  /** The command last run in a repository; empty when there was none. */
  const lastCommand = (repo: string) => useAppVM().values.repoCommand?.[repo] ?? "";

  function remember(repo: string, command: string) {
    const { values, saveSettings } = useAppVM();
    if (lastCommand(repo) !== command) void saveSettings({ ...values, repoCommand: { ...values.repoCommand, [repo]: command } });
  }

  /** Whether `command` is refused, asks first, or only reads; a refused one never runs. */
  const judge = (command: string) => runsApi.judgeCommand(command);

  /** Runs `command` on `commit`; `onProgress` gets what it prints. Throws "Stopped." after `stop`. */
  async function run(repo: string, commit: string, command: string, onProgress: (p: RunProgress) => void): Promise<RunOutcome> {
    remember(repo, command);
    return useWorkVM().during("tests", async (bar) => {
      const unlisten = await runsEvents.progress((p) => {
        // With {test} in it the command runs once for each test file.
        if (p.tests) bar.step(p.test - 1, p.tests);
        onProgress(p);
      });
      try {
        return await runsApi.runOnCommit(repo, commit, command);
      } finally {
        unlisten();
      }
    });
  }

  const stop = (repo: string) => runsApi.stopRun(repo);

  /** Deletes the folder the commands ran in; the next run makes it again. */
  async function deleteFolder(repo: string) {
    useNoticesStore().say(await runsApi.deleteRunFolder(repo));
  }

  /** Runs `action` while `onEvent` hears how the commits go. */
  async function listening<T>(onEvent: (e: CheckEvent) => void, action: () => Promise<T>): Promise<T> {
    const unlisten = await runsEvents.checking(onEvent);
    try {
      return await action();
    } finally {
      unlisten();
    }
  }

  /** Runs `command` on every commit, `atOnce` next to each other; ones with a result only with `again`. */
  function check(repo: string, commits: string[], command: string, opts: { again: boolean; atOnce: number }, onEvent: (e: CheckEvent) => void): Promise<CommitCheck[]> {
    remember(repo, command);
    return useWorkVM().during("tests", (bar) => {
      bar.steps(commits.map((name) => ({ name: name.slice(0, 7), size: 1 })));
      let done = 0;
      const hear = (e: CheckEvent) => {
        if (e.type === "done") bar.step(++done, commits.length);
        onEvent(e);
      };
      return listening(hear, () => runsApi.checkCommits(repo, commits, command, opts.again, opts.atOnce));
    });
  }

  // ---- bisect --------------------------------------------------------------------------------

  /** The marks of the bisect under way; null without one. */
  const bisect = (repo: string) => useRunsStore().bisects[repo] ?? null;
  function keepBisect(repo: string, marks: BisectMarks | null) {
    const { [repo]: _, ...others } = useRunsStore().bisects;
    useRunsStore().bisects = marks ? { ...others, [repo]: marks } : others;
  }

  const bisectStep = (repo: string, marks: BisectMarks) => runsApi.bisectStep(repo, marks);
  /** Lets `command` mark the commits until the first bad one is certain. */
  function bisectRun(repo: string, marks: BisectMarks, command: string, onEvent: (e: CheckEvent) => void): Promise<BisectStep> {
    remember(repo, command);
    return listening(onEvent, () => runsApi.bisectRun(repo, marks, command));
  }
  const bisectFiles = (repo: string, commit: string) => runsApi.bisectFiles(repo, commit);

  return { lastCommand, judge, run, stop, deleteFolder, check, bisect, keepBisect, bisectStep, bisectRun, bisectFiles };
});
