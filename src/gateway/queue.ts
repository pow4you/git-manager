// Gateway: Timed pushes and commits.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { LaneChoice, ReviewedPlan } from "./changes";

/** `plan`: a reviewed plan, its commits already written. `commit`: one queued before plans were. */
export type QueueAction =
  | { type: "push"; branch: string; remote: string; expect: string; commit: string | null }
  | { type: "plan"; drafted: { branch: string | null; commits: { hash: string; lane: number }[]; lanes: LaneChoice[] } }
  | { type: "commit"; branch: string; message: string; tree: string; parent: string | null };

export interface QueueItem {
  id: string;
  repo: string;
  label: string;
  action: QueueAction;
  /** Unix seconds. */
  due: number;
  created: number;
  state: "pending" | "running" | "done" | "failed";
  message: string | null;
  started: number | null;
  finished: number | null;
  group: string | null;
  step: number | null;
  steps: number | null;
}

export interface QueueState {
  items: QueueItem[];
  scheduler: { supported: boolean; active: boolean; error: string | null };
}

export interface QueueOutcome {
  id: string;
  repo: string;
  label: string;
  ok: boolean;
  message: string;
}

export interface DripSource {
  branch: string;
  remote: string;
  commits: { hash: string; subject: string; time: number }[];
  /** Those that failed their check; a merge can bring in one that is not in `commits`. */
  failing: { hash: string; subject: string; time: number }[];
}

export const queueApi = {
  queueList: () => invoke<QueueState>("queue_list"),
  queuePush: (repo: string, branch: string, due: number) => invoke<QueueState>("queue_push", { repo, branch, due }),
  dripSource: (repo: string, branch: string) => invoke<DripSource>("drip_source", { repo, branch }),
  /** `allowFailing`: push also past a commit that failed its check. */
  queueDrip: (repo: string, branch: string, dues: number[], allowFailing: boolean) =>
    invoke<QueueState>("queue_drip", { repo, branch, dues, allowFailing }),
  /** Writes the plan's commits now and puts them on their branches at `due`. */
  queueCommit: (repo: string, plan: ReviewedPlan, due: number) => invoke<QueueState>("queue_commit", { repo, ...plan, due }),
  queueCancel: (id: string, rest: boolean) => invoke<QueueState>("queue_cancel", { id, rest }),
  queueRunNow: (id: string) => invoke<QueueOutcome[]>("queue_run_now", { id }),
  queueClearFinished: () => invoke<QueueState>("queue_clear_finished"),
};

export const queueEvents = {
  /** The queue ran something, in the background or from Run now. Resolves to the function that stops listening. */
  ran: (handler: (outcomes: QueueOutcome[]) => void) => listen<QueueOutcome[]>("queue-ran", (e) => handler(e.payload)),
};
