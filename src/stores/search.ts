import { defineStore } from "pinia";
import type { Component } from "vue";
import { ref } from "vue";
import type { CommitHit } from "@/gateway/history";
import { usePersisted } from "@/persisted";

export const RESULT_KINDS = ["recent", "action", "branch", "tag", "stash", "commit", "file", "repo", "setting"] as const;
export type ResultKind = (typeof RESULT_KINDS)[number];

/** One thing search everything can find. */
export interface Result {
  /** Stable across searches: `branch:refs/heads/main`. Recent picks are kept by it. */
  key: string;
  kind: Exclude<ResultKind, "recent">;
  label: string;
  /** Muted on the right: a branch's upstream, a commit's author and age. */
  detail?: string;
  /** Muted letters at the start of `label`: the folder of a file or branch. */
  dim?: number;
  /** Other words it is found by. */
  words?: string;
  /** Its heading while nothing is typed: an action's. */
  topic?: string;
  disabled?: string | false;
  /** Its own icon, in place of its kind's: an action's. */
  icon?: Component;
  /** At the time of picking: x and y of the result, for a menu it opens. */
  run: (at: { x: number; y: number }) => void;
}

export interface ResultGroup {
  kind: ResultKind;
  /** In place of the kind's title: the actions of one topic. */
  title?: string;
  results: { result: Result; positions: readonly number[] }[];
  /** How many more matched than are shown. */
  more: number;
}

/** A result picked before; label and detail are kept for commits, which are only known while searching. */
export interface RecentPick {
  key: string;
  label: string;
  detail?: string;
}

/** Search everything (Ctrl+P): the query, what git found for it, and what was picked before.
 * Plain state; the history view-model (`search`) builds the groups and runs a pick. */
export const useSearchStore = defineStore("search", () => {
  const open = ref(false);
  const query = ref("");
  const activeKey = ref<string | null>(null);
  /** Groups opened past their first five. */
  const expanded = ref(new Set<ResultKind>());
  /** Picked results, newest first. */
  const recentPicks = usePersisted<RecentPick[]>("search-recent", []);
  /** The repository's files and the commits matching the query, asked of git while open. */
  const files = ref<string[]>([]);
  const commits = ref<CommitHit[]>([]);
  const commitsLoading = ref(false);

  return { open, query, activeKey, expanded, recentPicks, files, commits, commitsLoading };
});
