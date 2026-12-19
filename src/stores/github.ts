import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { GithubStatus, Identity } from "@/api";
import { api } from "@/api";
import { useNoticesStore } from "./notices";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { newest } from "@/newest";

/** How the forge names things, for labels: "pull request" on GitHub, "merge request" on GitLab. */
export interface ForgeWords {
  /** GitHub or GitLab. */
  forge: string;
  /** "pull request" or "merge request". */
  request: string;
  /** "Pull request" or "Merge request". */
  Request: string;
  /** The sign before a request number: # or !. */
  sign: string;
}

const GITHUB_WORDS: ForgeWords = { forge: "GitHub", request: "pull request", Request: "Pull request", sign: "#" };
const GITLAB_WORDS: ForgeWords = { forge: "GitLab", request: "merge request", Request: "Merge request", sign: "!" };

/** While a check runs, ask again after 20 s, doubling up to 2 minutes. */
const POLL_FIRST = 20_000;
const POLL_MAX = 120_000;

/**
 * Who commits in the open repository, and its pull or merge requests and checks on its forge
 * (GitHub or GitLab). The name stays "github" from before GitLab support.
 */
export const useGithubStore = defineStore("github", () => {
  const notices = useNoticesStore();
  const repos = useReposStore();
  const repo = useRepoStore();

  const identity = ref<Identity | null>(null);
  const status = ref<GithubStatus | null>(null);
  const loading = ref(false);
  let loadedAt = 0;
  const token = newest();
  let pollTimer: ReturnType<typeof setTimeout> | undefined;
  let pollDelay = POLL_FIRST;

  /** Labels for the open repository's forge; GitHub's when it has none. */
  const words = computed<ForgeWords>(() => (status.value?.repo?.kind === "gitlab" ? GITLAB_WORDS : GITHUB_WORDS));
  /** The forge's page for a branch or a commit of the open repository. */
  function webLink(what: "tree" | "commit", name: string): string | null {
    const r = status.value?.repo;
    if (!r) return null;
    return r.kind === "gitlab" ? `${r.webUrl}/-/${what}/${name}` : `${r.webUrl}/${what}/${name}`;
  }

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
  /** Neither on a forge nor with any remote yet: Publish instead of Push. */
  const canPublish = computed(() => !status.value?.repo && !repo.hasRemote);
  const canPush = computed(() => {
    const b = repo.headBranch;
    return !!b && (repo.hasRemote || !!status.value?.repo) && (!b.upstream || b.ahead > 0);
  });

  /** While a check of a shown branch or a shown pipeline runs, load again later, backing off; stop when none runs. */
  function schedulePoll() {
    clearTimeout(pollTimer);
    const running =
      status.value?.checks.some((c) => c.checks.state === "pending") ||
      status.value?.pipelines?.some((p) => p.state === "running" || p.state === "queued") ||
      status.value?.releases?.some((r) => r.runs?.some((p) => p.state === "running" || p.state === "queued"));
    if (!running || status.value?.stale) {
      pollDelay = POLL_FIRST;
      return;
    }
    pollTimer = setTimeout(() => {
      if (document.hasFocus()) void load();
      else schedulePoll();
    }, pollDelay);
    pollDelay = Math.min(pollDelay * 2, POLL_MAX);
  }

  /** Requests and checks; separate from `repo.refresh` because it talks to the forge. */
  async function load() {
    const current = repos.current;
    if (!current) return;
    const mine = token.begin();
    loading.value = true;
    clearTimeout(pollTimer);
    // The last known state from disk, the moment a repository opens.
    if (!status.value) {
      api
        .cachedForgeStatus(current.path)
        .then((cached) => {
          if (mine() && !status.value && cached) status.value = cached;
        })
        .catch(() => {});
    }
    try {
      const [id, gh] = await Promise.all([api.repoIdentity(current.path), api.githubStatus(current.path)]);
      if (!mine()) return;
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
        if (mine()) repo.branchInfo = fresh;
      }
    } catch (e) {
      if (mine()) notices.fail(e);
    } finally {
      if (mine()) {
        loading.value = false;
        schedulePoll();
      }
    }
  }

  /** On window focus the forge is asked at most every two minutes; Fetch and Refresh ask right away. */
  function loadIfStale() {
    if (Date.now() - loadedAt > 120_000) void load();
  }

  function reset() {
    token.drop();
    clearTimeout(pollTimer);
    pollDelay = POLL_FIRST;
    loading.value = false;
    identity.value = null;
    status.value = null;
  }

  function open(url: string) {
    openUrl(url).catch((e) => notices.fail(e));
  }

  return {
    identity,
    status,
    loading,
    words,
    webLink,
    pushRemote,
    canPublish,
    canPush,
    prBases,
    load,
    loadIfStale,
    reset,
    open,
  };
});
