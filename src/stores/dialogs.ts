import { defineStore } from "pinia";
import type { Component } from "vue";
import { computed, ref } from "vue";
import type { CommitPlan, Divergence, Release, ReviewedPlan, StepAction } from "@/api";
import type { CommitCheck } from "@/commitCheck";

/** Reshape opened from a shortcut: one commit's action, or a new order from dragging in the graph. */
export interface ReshapePreset {
  hash?: string;
  action?: StepAction;
  /** Commits oldest first. */
  order?: string[];
}

export interface ConfirmOptions {
  title: string;
  message: string;
  warning?: string;
  /** Files the conflict check expects to conflict, under a sentence on what happens then. */
  conflicts?: { message: string; files: string[] };
  /** The git command it runs, shown in the dialog. */
  command?: string;
  confirmLabel: string;
  /** Lines shown in a small scrolling box, e.g. the changes a removal would lose. */
  lines?: string[];
  danger?: boolean;
  note?: string;
  /** A second way forward, a button between Cancel and confirm (see `choose`). */
  other?: string;
  otherIcon?: Component;
}

/** What each dialog opens with. The dialog reads everything else from the stores. */
export interface DialogPayloads {
  cleanup: {};
  /** `from`: the oldest commit to change; null for the branch's own commits. */
  reshape: { from: string | null; preset: ReshapePreset | null };
  /** The board opens unsorted; `sorted`: with the suggested branches, asked for by what opened it. */
  resplit: { branch: string; base?: string | null; moveOff?: boolean; intoChildren?: boolean; sorted?: boolean };
  review: { plan: CommitPlan };
  /** `plan`: the commits to make later; `queued` runs once they are in the queue. */
  schedule: { mode: "push" | "drip"; branch: string } | { mode: "commit"; branch: string; plan: ReviewedPlan; queued?: () => void };
  redate: { branch: string };
  merge: { source: string; target: string };
  createPr: { branch: string };
  /** `branch`: preselected when the forge has it; else the checked-out, else the default branch. */
  runPipeline: { branch?: string };
  newWorkflow: {};
  /** `label` names the commit in the dialog. */
  runCommand: { hash: string; label: string };
  /** The stack a branch is in: brought up to date, every commit checked, a request per branch. */
  syncStack: { branch: string };
  checkStack: { branch: string };
  stackRequests: { branch: string };
  /** Find the first bad commit; without marks it goes on where it was. */
  bisect: { good?: string; bad?: string };
  branch:
    | { mode: "create"; start: string; commitLabel?: string; subject?: string; parent?: string }
    | { mode: "rename"; from: string };
  parent: { branch: string };
  commitTarget: { mode: "move" | "copy"; hash: string; subject: string };
  /** `how`: only that way is offered, since it was asked for. */
  sync: { mode: "pull" | "update"; info: Divergence; bases?: string[]; how?: "rebase" };
  /** `force`: replaces the upstream, from the Pull dialog. */
  push: { branch: string; force?: boolean };
  /** What is off about a commit, before it is made. */
  commitCheck: { check: CommitCheck };
  /** Where the checked-out branch would conflict with others. */
  radar: {};
  /** What is staged, into the earlier commits it belongs to. */
  absorb: {};
  /** The recorded conflict resolutions. */
  recordings: {};
  /** `paths`: the files; none means every change. */
  discard: { paths: string[] };
  /** Every version of the change that the commit `hash` belongs to. */
  changeHistory: { hash: string };
  /** What changed in the patches of the newest operation that rewrote commits. */
  patches: {};
  stash: {};
  /** `start`: a branch, tag or commit; `label` names a commit in the dialog. */
  worktree: { start: string; label?: string };
  /** `target`: the commit to tag; `label` names it in the dialog. */
  tag: { target: string; label?: string };
  addRepo: {};
  newRepo: {};
  clone: {};
  /** Fetch what a partial clone lacks: more history, all files, other folders, every branch. */
  completeClone: { action: "history" | "files" | "folders" | "branches" };
  /** Size, shape and upkeep of the repository, and `git maintenance`. */
  health: {};
  /** Every moment of the repository, or (`tab`) what can come back. */
  timeline: { tab?: "moments" | "back" };
  publish: {};
  /** `tag`: the tag to release; null picks the newest one without a release. */
  release: { tag: string | null };
  /** The title and notes of a release that is there already. */
  editRelease: { release: Release };
  /** Files from this computer onto a draft release. */
  attachFiles: { release: Release };
  /** A bug report, an idea, or a report of crashes from earlier runs. */
  feedback: { report?: "bug" | "idea" | "crash" };
  /** Missing tools and new versions, offered at start (see the updates store). */
  setup: {};
  confirm: ConfirmOptions & { resolve: (answer: boolean | "other") => void };
}
export type DialogKind = keyof DialogPayloads;
export type DialogRequest<K extends DialogKind = DialogKind> = K extends DialogKind
  ? { id: number; kind: K } & DialogPayloads[K]
  : never;

/** The open dialogs, the newest on top. Every dialog is opened and closed here. */
export const useDialogsStore = defineStore("dialogs", () => {
  const stack = ref<DialogRequest[]>([]);
  let nextId = 0;

  const isOpen = computed(() => stack.value.length > 0);

  function open<K extends DialogKind>(kind: K, ...payload: {} extends DialogPayloads[K] ? [DialogPayloads[K]?] : [DialogPayloads[K]]) {
    const request = { id: ++nextId, kind, ...(payload[0] ?? {}) } as DialogRequest<K>;
    stack.value.push(request);
    return request;
  }

  function close(request: { id: number }) {
    stack.value = stack.value.filter((r) => r.id !== request.id);
  }

  /** Asks; resolves true on the confirm button, false on cancel, Escape or the backdrop. */
  function confirm(options: ConfirmOptions): Promise<boolean> {
    return choose(options).then((answer) => answer === true);
  }

  /** Confirm with a second way forward (`other`): true, "other", or false for Cancel. */
  function choose(options: ConfirmOptions): Promise<boolean | "other"> {
    return new Promise((resolve) => {
      const request = open("confirm", {
        ...options,
        resolve: (answer: boolean | "other") => {
          close(request);
          resolve(answer);
        },
      });
    });
  }

  return { stack, isOpen, open, close, confirm, choose };
});
