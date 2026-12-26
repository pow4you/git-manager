// View-model: stacks, branches on top of each other: whether they still apply on the branch they
// start from (asked whenever the branches changed, so after every fetch too), how their commits
// were checked, syncing them and their requests. Reads the repo and repos stores, asks the backend
// (`@/gateway/stacks`) and writes the stacks store. Views read this, never the store.
import { defineStore } from "pinia";
import { watch } from "vue";
import type { StackOutcome } from "@/gateway/stacks";
import { useSettingsStore } from "@/stores/settings";
import { withRequestLine } from "@/support";
import { stacksApi } from "@/gateway/stacks";
import { newest } from "@/newest";
import { useNoticesStore } from "@/stores/notices";
import { useRepoStore } from "@/stores/repo";
import { useReposStore } from "@/stores/repos";
import { useStacksStore } from "@/stores/stacks";
import { useForgeVM } from "./forge";
import { useSyncVM } from "./sync";
import { useWorkVM } from "./work";

export const useStacksVM = defineStore("stacksVM", () => {
  const stacks = useStacksStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const notices = useNoticesStore();

  const path = () => repos.current?.path ?? "";
  /** The protected branches: stacks start from them. */
  const keep = () => [...(repo.roles?.protected ?? [])];

  const fitToken = newest();
  const checkToken = newest();

  /** Tries every stack in memory; what is known stays when that fails. */
  async function loadFits() {
    const mine = fitToken.begin();
    try {
      const fits = await stacksApi.stackFits(path(), keep());
      if (mine()) stacks.fits = Object.fromEntries(fits.map((f) => [f.branch, f]));
    } catch {
      // No default branch, say: the branches simply carry no mark.
      if (mine()) stacks.fits = {};
    }
  }

  async function loadChecks() {
    const mine = checkToken.begin();
    try {
      const found = await stacksApi.stackChecks(path(), keep());
      if (!mine()) return;
      stacks.checks = found.checks;
      stacks.untested = new Set(found.untested);
    } catch {
      // The graph shows no marks then.
    }
  }

  watch(
    () => repo.branchInfo,
    (info) => {
      if (info && repos.current) {
        void loadFits();
        void loadChecks();
        return;
      }
      fitToken.drop();
      checkToken.drop();
      stacks.fits = {};
      stacks.checks = {};
      stacks.untested = new Set();
    },
    { immediate: true },
  );

  const fitOf = (branch: string) => stacks.fits[branch] ?? null;
  /** A branch that is in a stack: a local one that carries no others by role. */
  const inStack = (branch: string) => branch !== repo.branchInfo?.defaultBranch && !repo.roles?.protected.has(branch);
  const checkOf = (hash: string) => stacks.checks[hash] ?? null;
  const isUntested = (hash: string) => stacks.untested.has(hash);

  const commits = (branch: string) => stacksApi.stackCommits(path(), branch, keep());
  const previewSync = (branch: string) => useWorkVM().during("stackLook", () => stacksApi.syncStackPreview(path(), branch, keep()));
  /** A new request's text mentions Git Manager when Settings says so. */
  async function requests(branch: string) {
    const found = await stacksApi.stackRequests(path(), branch, keep());
    if (!useSettingsStore().values.supportRequests) return found;
    return { ...found, requests: found.requests.map((r) => (r.number ? r : { ...r, body: withRequestLine(r.body) })) };
  }

  /** Says what was done, and what did not work after it; `after` runs before the reload. */
  async function finish(outcome: StackOutcome, after: () => void) {
    after();
    notices.clearError();
    notices.say(outcome.message);
    if (outcome.problems.length) notices.fail(outcome.problems.join("\n"));
    await useSyncVM().settled({ keepError: true });
    void useForgeVM().load();
  }

  async function sync(branch: string, basis: string, archived: string[], push: boolean, after: () => void) {
    await finish(await useWorkVM().during("stackSync", () => stacksApi.syncStack(path(), branch, keep(), basis, archived, push)), after);
  }

  async function openRequests(
    branch: string,
    texts: { branch: string; title: string; body: string }[],
    opts: { draft: boolean; link: boolean },
    after: () => void,
  ) {
    await finish(await stacksApi.openStackRequests(path(), branch, keep(), texts, opts.draft, opts.link), after);
  }

  return { fitOf, inStack, checkOf, isUntested, loadChecks, commits, previewSync, requests, sync, openRequests };
});
