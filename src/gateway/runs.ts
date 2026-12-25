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

/** How a command went on a commit; `cached`: it ran earlier. */
export interface CommitCheck {
  hash: string;
  state: "passed" | "failed" | "skipped";
  command: string;
  code: number | null;
  seconds: number;
  /** Unix seconds. */
  at: number;
  /** The end of what it printed; empty where many are listed. */
  output: string;
  cached: boolean;
}

/** What happens while commits are checked. */
export type CheckEvent =
  | { type: "started"; hash: string }
  | { type: "printed"; hash: string; text: string }
  | { type: "done"; check: CommitCheck };

/** What a bisect knows: commits, or names of commits. */
export interface BisectMarks {
  good: string[];
  bad: string;
  skipped: string[];
}

export interface Suspect {
  hash: string;
  subject: string;
}

export interface BisectStep extends BisectMarks {
  /** The commit to try next. */
  next: Suspect | null;
  /** How many commits it could still be, and about how many tries that takes. */
  left: number;
  steps: number;
  /** The first bad commit, once it is certain. */
  found: Suspect | null;
  /** What it could be, when only skipped commits are left. */
  suspects: Suspect[];
}

/** Whether a command is refused (`why`), asks first, or only reads. */
export interface CommandJudgement {
  verdict: "refused" | "asks" | "reads";
  why: string;
}

export const runsApi = {
  judgeCommand: (command: string) => invoke<CommandJudgement>("judge_command", { command }),
  runOnCommit: (repo: string, commit: string, command: string) => invoke<RunOutcome>("run_on_commit", { repo, commit, command }),
  /** Stops the command; `runOnCommit` then fails with "Stopped.". */
  stopRun: (repo: string) => invoke<void>("stop_run", { repo }),
  /** Deletes the folder the commands ran in, with what was installed and built there. */
  deleteRunFolder: (repo: string) => invoke<string>("delete_run_folder", { repo }),
  /** Checks commits, `atOnce` next to each other; those with a result are not run, unless `again`. */
  checkCommits: (repo: string, commits: string[], command: string, again: boolean, atOnce: number) =>
    invoke<CommitCheck[]>("check_commits", { repo, commits, command, again, atOnce }),
  bisectStep: (repo: string, marks: BisectMarks) => invoke<BisectStep>("bisect_step", { repo, marks }),
  /** Lets `command` mark the commits until the first bad one is found. */
  bisectRun: (repo: string, marks: BisectMarks, command: string) => invoke<BisectStep>("bisect_run", { repo, marks, command }),
  /** Checks a commit out in the app's folder; gives that folder. */
  bisectFiles: (repo: string, commit: string) => invoke<string>("bisect_files", { repo, commit }),
};

export const runsEvents = {
  progress: (handler: (progress: RunProgress) => void) => listen<RunProgress>("run-progress", (e) => handler(e.payload)),
  checking: (handler: (event: CheckEvent) => void) => listen<CheckEvent>("commit-check", (e) => handler(e.payload)),
};
