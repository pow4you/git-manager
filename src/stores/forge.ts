import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { Identity } from "@/gateway/accounts";
import type { ForgeStatus } from "@/gateway/forge";
import { useRepoStore } from "./repo";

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

/**
 * Who commits in the open repository, and its pull or merge requests, checks, pipelines and
 * releases on its forge (GitHub or GitLab). Plain state and what follows from it; the forge
 * view-model (`@/viewmodels/forge`) fills it.
 */
export const useForgeStore = defineStore("forge", () => {
  const repo = useRepoStore();

  const identity = ref<Identity | null>(null);
  const status = ref<ForgeStatus | null>(null);
  const loading = ref(false);
  /** When the forge was last asked, ms; 0 before the first answer. */
  const loadedAt = ref(0);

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

  return { identity, status, loading, loadedAt, words, webLink, pushRemote, canPublish, canPush, prBases };
});
