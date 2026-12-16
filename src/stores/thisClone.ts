import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type { CloneState } from "@/api";
import { api } from "@/api";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";

/**
 * What the open repository holds less of than the whole repository (a shallow, partial,
 * single-branch or sparse clone), for the This clone part of the sidebar. Read again after every
 * refresh; it is a few `git config` reads.
 */
export const useThisCloneStore = defineStore("thisClone", () => {
  const repos = useReposStore();
  const repo = useRepoStore();
  const state = ref<CloneState | null>(null);

  async function load() {
    const path = repos.current?.path;
    if (!path) {
      state.value = null;
      return;
    }
    try {
      const s = await api.cloneState(path);
      if (repos.current?.path === path) state.value = s;
    } catch {
      if (repos.current?.path === path) state.value = null;
    }
  }
  watch(() => [repos.current?.path, repo.version], () => void load(), { immediate: true });

  /** Whether the clone holds less than the whole repository. */
  const partial = computed(() => {
    const s = state.value;
    return !!s && !!(s.shallowSince || s.filter || s.singleBranch || s.folders);
  });

  return { state, partial, load };
});
