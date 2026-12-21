// Part of the changes view-model: the commit message of each stage. A stage is a set of staged
// files; its message comes back when the same files are staged again. Nothing here touches the
// screen: the view-model says where it is (`move`) and what is typed (`write`).
import type { Suggestion } from "@/gateway/changes";

export interface Draft {
  summary: string;
  description: string;
  /** The suggestion it holds, to tell untouched fields from edited ones. */
  suggested: Suggestion | null;
}

/** `head`: the commit checked out when it was written. `taken`: it was typed before anything was
 * staged and is unchanged since, so it goes back there when the stage is left. */
type Kept = Draft & { head: string | null; taken?: boolean };

export interface Drafts {
  /** Typed while nothing is staged: for whatever is staged next. */
  loose: Draft;
  /** By stage, oldest first. */
  stages: Record<string, Kept>;
}

/** The stage of a commit being split: one message, whatever is staged. */
const SPLIT = "split:";
/** The most stages remembered for a repository. */
const MAX_STAGES = 30;

export const NO_DRAFT: Draft = { summary: "", description: "", suggested: null };

export const stageOf = (paths: string[]): string => [...paths].sort().join("\n");
export const splitStage = (hash: string): string => SPLIT + hash;

const pathsOf = (stage: string) => (stage.startsWith(SPLIT) ? [] : stage.split("\n").filter(Boolean));
const overlap = (a: string, b: string) => pathsOf(a).some((p) => pathsOf(b).includes(p));
const isEmpty = (d: Draft) => !d.summary && !d.description;
const plain = ({ summary, description, suggested }: Draft): Draft => ({ summary, description, suggested });

/** Without the fields that still hold the suggestion: it described something else. */
const edited = (d: Draft): Draft => ({
  summary: d.summary === d.suggested?.summary ? "" : d.summary,
  description: d.description === d.suggested?.description ? "" : d.description,
  suggested: null,
});

/** What was stored: also the one draft per repository of earlier versions. */
export function readDrafts(raw: Partial<Drafts & Draft> | undefined): Drafts {
  const { loose = raw, stages = {} } = raw ?? {};
  return { loose: { ...NO_DRAFT, ...plain({ ...NO_DRAFT, ...loose }) }, stages: { ...stages } };
}

export const hasDrafts = (d: Drafts) => !isEmpty(d.loose) || Object.keys(d.stages).length > 0;

export function stageDrafts() {
  let all = readDrafts(undefined);
  /** The stage on screen: "" with nothing staged, null before the files are known. */
  let at: string | null = null;

  /** Another repository: its stored messages, with no stage on screen yet. */
  function open(saved: Drafts) {
    all = saved;
    at = null;
  }

  /** What is in the fields now. */
  function write(d: Draft, head: string | null) {
    if (at === null) return;
    if (at === "") {
      all.loose = plain(d);
      return;
    }
    const was = all.stages[at];
    // Put last again: the ones not used longest are dropped first.
    delete all.stages[at];
    if (isEmpty(d)) return;
    const taken = was?.taken && was.summary === d.summary && was.description === d.description;
    all.stages[at] = { ...plain(d), head, ...(taken ? { taken } : {}) };
    for (const old of Object.keys(all.stages).slice(0, -MAX_STAGES)) delete all.stages[old];
  }

  /**
   * Another stage is on screen; gives its message. One that was there before has its own. One that
   * shares files with the stage left is the same one, grown or shrunk, so its message comes along.
   * Any other starts with what was typed while nothing was staged. `committed`: the stage left was
   * committed, so its message is done with; only what was typed by hand stays.
   */
  function move(to: string, head: string | null, committed = false): Draft {
    const from = at;
    at = to;
    const left = from ? all.stages[from] : undefined;
    if (from && left && from !== to) {
      const same = overlap(from, to);
      if (same && !all.stages[to]) {
        delete all.stages[from];
        all.stages[to] = left;
      } else if (!same && (committed || left.taken || from.startsWith(SPLIT))) {
        delete all.stages[from];
        const back = committed ? edited(left) : left.taken ? plain(left) : NO_DRAFT;
        if (!isEmpty(back)) all.loose = back;
      }
    }
    if (to && !all.stages[to] && !isEmpty(all.loose)) {
      all.stages[to] = { ...all.loose, head, taken: true };
      all.loose = NO_DRAFT;
    }
    return plain((to ? all.stages[to] : all.loose) ?? NO_DRAFT);
  }

  /** Forgets stages that were committed elsewhere: none of their files has changes and HEAD moved. */
  function prune(changed: string[], head: string | null) {
    const still = new Set(changed);
    for (const [stage, kept] of Object.entries(all.stages))
      if (stage !== at && kept.head !== head && !pathsOf(stage).some((p) => still.has(p))) delete all.stages[stage];
  }

  return { open, write, move, prune, all: () => all, at: () => at };
}
