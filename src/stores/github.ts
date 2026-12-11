import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { GithubStatus, Identity } from "@/api";
import { api } from "@/api";
import { useNoticesStore } from "./notices";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";

/** Who commits in the open repository, and its pull requests and checks on GitHub. */
export const useGithubStore = defineStore("github", () => {
  const notices = useNoticesStore();
  const repos = useReposStore();
  const repo = useRepoStore();

  const identity = ref<Identity | null>(null);
  const status = ref<GithubStatus | null>(null);
  const loading = ref(false);
  let loadedAt = 0;
  let token = 0;

  /** Local branches a pull request from `branch` can go into, the default branch first. */
  function prBases(branch: string): string[] {
    const list = repo.localBranches.filter((b) => b !== branch);
    const def = repo.branchInfo?.defaultBranch;
    return def ? [def, ...list.filter((b) => b !== def)] : list;
  }

  /** The remote the current branch pushes to. */
  const pushRemote = computed(
    () => status.value?.repo?.remote ?? repo.headBranch?.upstream?.split("/")[0] ?? "origin",
  );
  /** Neither on GitHub nor with any remote yet: Publish instead of Push. */
  const canPublish = computed(() => !status.value?.repo && !repo.hasRemote);
  const canPush = computed(() => {
    const b = repo.headBranch;
    return !!b && (repo.hasRemote || !!status.value?.repo) && (!b.upstream || b.ahead > 0);
  });

  /** PRs and checks; separate from `repo.refresh` because it talks to GitHub. */
  async function load() {
    const current = repos.current;
    if (!current) return;
    const mine = ++token;
    loading.value = true;
    try {
      const [id, gh] = await Promise.all([api.repoIdentity(current.path), api.githubStatus(current.path)]);
      if (mine !== token) return;
      identity.value = id;
      status.value = gh;
      loadedAt = Date.now();
      // GitHub's default branch outranks init.defaultBranch and the usual names; reload the
      // branches when it decides differently.
      const info = repo.branchInfo;
      if (
        gh.defaultBranch &&
        info &&
        ["init.defaultBranch", "name", ""].includes(info.defaultSource) &&
        gh.defaultBranch !== info.defaultBranch
      ) {
        const fresh = await api.listBranches(current.path);
        if (mine === token) repo.branchInfo = fresh;
      }
    } catch (e) {
      if (mine === token) notices.fail(e);
    } finally {
      if (mine === token) loading.value = false;
    }
  }

  /** On window focus GitHub is asked at most every two minutes; Fetch and Refresh ask right away. */
  function loadIfStale() {
    if (Date.now() - loadedAt > 120_000) void load();
  }

  function reset() {
    token++;
    loading.value = false;
    identity.value = null;
    status.value = null;
  }

  function open(url: string) {
    openUrl(url).catch((e) => notices.fail(e));
  }

  return { identity, status, loading, pushRemote, canPublish, canPush, prBases, load, loadIfStale, reset, open };
});
