// Gateway: Timed pushes and commits.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type QueueAction =
  | { type: "Push"; branch: string; remote: string; expect: string; commit: string | null }
  | { type: "Commit"; branch: string; message: string; tree: string; parent: string | null };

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
}

export const queueApi = {
  queueList: () => invoke<QueueState>("queue_list"),
  queuePush: (repo: string, branch: string, due: number) => invoke<QueueState>("queue_push", { repo, branch, due }),
  dripSource: (repo: string, branch: string) => invoke<DripSource>("drip_source", { repo, branch }),
  queueDrip: (repo: string, branch: string, dues: number[]) => invoke<QueueState>("queue_drip", { repo, branch, dues }),
  queueCommit: (repo: string, message: string, due: number) => invoke<QueueState>("queue_commit", { repo, message, due }),
  queueCancel: (id: string, rest: boolean) => invoke<QueueState>("queue_cancel", { id, rest }),
  queueRunNow: (id: string) => invoke<QueueOutcome[]>("queue_run_now", { id }),
  queueClearFinished: () => invoke<QueueState>("queue_clear_finished"),
};

export const queueEvents = {
  /** The queue ran something, in the background or from Run now. Resolves to the function that stops listening. */
  ran: (handler: (outcomes: QueueOutcome[]) => void) => listen<QueueOutcome[]>("queue-ran", (e) => handler(e.payload)),
};
