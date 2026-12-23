// Gateway: Runs. The repository's own test or build command on a commit, in a folder of the app.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** How a command on a commit went. */
export interface RunOutcome {
  passed: boolean;
  /** The exit code of the last command that failed, else 0; null when a signal ended it. */
  code: number | null;
  seconds: number;
  /** The end of what it printed. */
  output: string;
  /** The test files that failed, for a command with `{test}`. */
  failed: string[];
  /** Test files whose coverage was read. */
  covered: number;
}

/** What a running command printed since the last time. */
export interface RunProgress {
  text: string;
  /** The test file it is on, from 1, and how many there are; 0 without `{test}`. */
  test: number;
  tests: number;
}

export const runsApi = {
  runOnCommit: (repo: string, commit: string, command: string) => invoke<RunOutcome>("run_on_commit", { repo, commit, command }),
  /** Stops the command; `runOnCommit` then fails with "Stopped.". */
  stopRun: (repo: string) => invoke<void>("stop_run", { repo }),
  /** Deletes the folder the commands ran in, with what was installed and built there. */
  deleteRunFolder: (repo: string) => invoke<string>("delete_run_folder", { repo }),
};

export const runsEvents = {
  progress: (handler: (progress: RunProgress) => void) => listen<RunProgress>("run-progress", (e) => handler(e.payload)),
};
