import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { RepoEntry } from "@/gateway/repositories";
import { json, text, usePersisted } from "@/persisted";

/**
 * The repositories the app knows and the one that is open. Plain state; the repositories
 * view-model (`@/viewmodels/repositories`) loads, opens, adds and removes them.
 */
export const useReposStore = defineStore("repos", () => {
  const list = ref<RepoEntry[]>([]);
  const current = ref<RepoEntry | null>(null);
  /** Path of the repository open last, reopened on start. */
  const lastPath = usePersisted<string | null>("currentRepo", null, text);
  /** Worktrees opened from the sidebar; not in the list, but reopened on start like a repository. */
  const worktrees = usePersisted<RepoEntry[]>("opened-worktrees", [], json());

  /** New repositories and clones go next to the current one by default, e.g. WebstormProjects. */
  const defaultParent = computed(() => current.value?.path.replace(/[\\/][^\\/]+[\\/]?$/, "") ?? "");

  return { list, current, lastPath, worktrees, defaultParent };
});
