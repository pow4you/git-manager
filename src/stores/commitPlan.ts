import { defineStore } from "pinia";
import { computed, ref, watch } from "vue";
import type { CommitPlan, PlanOptions } from "@/api";
import { api } from "@/api";
import { useChangesStore } from "./changes";
import { useDialogsStore } from "./dialogs";
import { useNoticesStore } from "./notices";
import { useOperationsStore } from "./operations";
import { useRepoStore } from "./repo";
import { useReposStore } from "./repos";
import { useUiStore } from "./ui";

/**
 * Committing from the Changes view. Commit writes what is staged as one commit; only its branch is
 * picked: the checked-out one, or the branch it belongs on (a child it builds on, a new branch off
 * a protected or busy one). Suggest split cuts the changes into several commits on their branches
 * and opens the review sheet. Both are worked out in the background while Changes is open, so their
 * buttons can say what they would do.
 */
export const useCommitPlanStore = defineStore("commitPlan", () => {
  const changes = useChangesStore();
  const dialogs = useDialogsStore();
  const notices = useNoticesStore();
  const operations = useOperationsStore();
  const repo = useRepoStore();
  const repos = useReposStore();
  const ui = useUiStore();

  /** The branch commits go to: the checked-out one, or the one an operation is on. */
  const branch = computed(() => repo.branchInfo?.head ?? repo.op?.branch ?? null);
  /** A commit being split into parts. */
  const splitting = computed(() => repo.op?.split ?? null);
  const active = computed(() => ui.view === "changes" && !!repos.current);

  const canCommit = computed(() => !changes.busy && changes.stagedCount > 0);
  const canSplit = computed(() => !changes.busy && repo.files.length > 0);

  const planOptions = (oneCommit: boolean, noBranching = false): PlanOptions => ({
    message: changes.fullMessage(),
    protected: repo.headProtected,
    startFrom: repo.roles?.startFrom ?? null,
    noBranching: noBranching || !!splitting.value || !branch.value,
    oneCommit,
  });

  /** Runs `make` a while after the sources stop changing; only the newest result is kept. */
  function background(
    sources: () => unknown[],
    skip: () => boolean,
    delay: number,
    make: (path: string) => Promise<CommitPlan>,
  ) {
    const result = ref<CommitPlan | null>(null);
    let timer: ReturnType<typeof setTimeout> | undefined;
    let token = 0;
    watch(
      sources,
      () => {
        clearTimeout(timer);
        const mine = ++token;
        const path = repos.current?.path;
        if (!active.value || !path) return;
        if (skip()) {
          result.value = null;
          return;
        }
        timer = setTimeout(async () => {
          const p = await make(path).catch(() => null);
          if (mine === token) result.value = p;
        }, delay);
      },
      { immediate: true },
    );
    return result;
  }

  /** What Commit would do with what is staged. */
  const preview = background(
    () => [active.value, changes.summary, changes.description, changes.stagedCount, repo.version, repo.headProtected],
    () => !changes.stagedCount,
    300,
    (path) => api.commitPlan(path, planOptions(true)),
  );

  /** What Suggest split would do. */
  const splitPreview = background(
    () => [active.value, changes.summary, changes.description, changes.stagedCount, repo.files.length, repo.version, repo.headProtected],
    () => !repo.files.length,
    500,
    (path) => api.commitPlan(path, planOptions(false)),
  );

  /** The branch the commit goes to when it is not the checked-out one. */
  const elsewhere = computed(() => {
    const p = preview.value;
    return p && !p.direct && p.commits.length === 1 ? p.lanes[p.commits[0].lane] : null;
  });

  /** One commit from what is staged: where the plan puts it, or on the checked-out branch with
   * `here`. A commit for another branch switches to it. */
  async function commit(here = false) {
    const path = repos.current?.path;
    if (!canCommit.value || !path) return;
    changes.busy = true;
    try {
      const plan = await api.commitPlan(path, planOptions(true, here));
      const c = plan.commits[0];
      const message = changes.summary.trim()
        ? changes.fullMessage()
        : c.description
          ? `${c.summary}\n\n${c.description}`
          : c.summary;
      const choice = (i: number) => {
        const l = plan.lanes[i];
        return { branch: l.branch, kind: l.kind, start: l.start, parent: l.parent };
      };
      const lanes = c.lane === 0 ? [choice(0)] : [choice(0), choice(c.lane)];
      const done = await api.commitPlanApply(path, [{ message, units: c.units, lane: c.lane === 0 ? 0 : 1 }], lanes, false);
      await operations.committed(done);
    } catch (e) {
      notices.fail(e);
    } finally {
      changes.busy = false;
    }
  }

  /** Cuts the changes (what is staged, or everything when nothing is) into commits on their
   * branches, and opens the review sheet. */
  async function suggestSplit() {
    const path = repos.current?.path;
    if (!canSplit.value || !path) return;
    changes.busy = true;
    try {
      dialogs.open("review", { plan: await api.commitPlan(path, planOptions(false)) });
    } catch (e) {
      notices.fail(e);
    } finally {
      changes.busy = false;
    }
  }

  return { branch, splitting, canCommit, canSplit, preview, splitPreview, elsewhere, commit, suggestSplit };
});
